use crate::{map_sqlx_err, Database};
use chrono::{Duration, Utc};
use domain::{new_id, now_iso, DomainError, DomainResult, Job, JobStatus};
use sqlx::Row;

#[derive(Clone)]
pub struct JobRepo {
    db: Database,
}

impl JobRepo {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    /// Enqueues a durable job. If `idempotency_key` already exists, returns the existing job without duplicating.
    pub async fn enqueue(
        &self,
        job_type: &str,
        payload: serde_json::Value,
        priority: i64,
        max_attempts: i64,
        idempotency_key: Option<&str>,
    ) -> DomainResult<(Job, bool)> {
        if let Some(key) = idempotency_key {
            if let Some(existing) = self.find_by_idempotency_key(key).await? {
                return Ok((existing, false));
            }
        }
        let id = new_id();
        let now = now_iso();
        sqlx::query(
            "INSERT INTO jobs (
                id, job_type, payload_json, status, priority, attempts, max_attempts,
                scheduled_at, idempotency_key, created_at
             ) VALUES (?, ?, ?, ?, ?, 0, ?, ?, ?, ?)",
        )
        .bind(&id)
        .bind(job_type)
        .bind(payload.to_string())
        .bind(JobStatus::Queued.as_str())
        .bind(priority)
        .bind(max_attempts)
        .bind(&now)
        .bind(idempotency_key)
        .bind(&now)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;

        Ok((self.get(&id).await?, true))
    }

    pub async fn find_by_idempotency_key(&self, key: &str) -> DomainResult<Option<Job>> {
        let row = sqlx::query(
            "SELECT * FROM jobs WHERE idempotency_key = ? LIMIT 1",
        )
        .bind(key)
        .fetch_optional(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(row.as_ref().map(row_to_job))
    }

    pub async fn get(&self, id: &str) -> DomainResult<Job> {
        let row = sqlx::query("SELECT * FROM jobs WHERE id = ?")
            .bind(id)
            .fetch_optional(self.db.pool())
            .await
            .map_err(map_sqlx_err)?
            .ok_or_else(|| DomainError::NotFound {
                entity: "job".into(),
                id: id.into(),
            })?;
        Ok(row_to_job(&row))
    }

    pub async fn list(&self, limit: i64) -> DomainResult<Vec<Job>> {
        let rows = sqlx::query(
            "SELECT * FROM jobs ORDER BY created_at DESC LIMIT ?",
        )
        .bind(limit)
        .fetch_all(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(rows.iter().map(row_to_job).collect())
    }

    /// Atomically claims the next eligible job and acquires a lease.
    pub async fn claim_next(
        &self,
        lease_seconds: i64,
        exclude_job_types: &[&str],
    ) -> DomainResult<Option<Job>> {
        let now = Utc::now();
        let now_str = now.to_rfc3339();
        let lease_until = (now + Duration::seconds(lease_seconds)).to_rfc3339();

        let mut tx = self.db.pool().begin().await.map_err(map_sqlx_err)?;
        let rows = sqlx::query(
            "SELECT * FROM jobs
             WHERE status IN ('queued', 'retry_wait') AND scheduled_at <= ?
             ORDER BY priority ASC, scheduled_at ASC
             LIMIT 10",
        )
        .bind(&now_str)
        .fetch_all(&mut *tx)
        .await
        .map_err(map_sqlx_err)?;

        let candidate = rows.iter().find(|r| {
            let jt: String = r.get("job_type");
            !exclude_job_types.contains(&jt.as_str())
        });

        let Some(row) = candidate else {
            tx.commit().await.map_err(map_sqlx_err)?;
            return Ok(None);
        };

        let id: String = row.get("id");
        let attempt_num: i64 = row.get::<i64, _>("attempts") + 1;

        let updated = sqlx::query(
            "UPDATE jobs
             SET status = 'running', attempts = ?, started_at = ?, lease_until = ?
             WHERE id = ? AND status IN ('queued', 'retry_wait')",
        )
        .bind(attempt_num)
        .bind(&now_str)
        .bind(&lease_until)
        .bind(&id)
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx_err)?;

        if updated.rows_affected() == 0 {
            tx.commit().await.map_err(map_sqlx_err)?;
            return Ok(None);
        }

        sqlx::query(
            "INSERT INTO job_attempts (id, job_id, attempt_number, started_at, status)
             VALUES (?, ?, ?, ?, 'running')",
        )
        .bind(new_id())
        .bind(&id)
        .bind(attempt_num)
        .bind(&now_str)
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx_err)?;

        tx.commit().await.map_err(map_sqlx_err)?;
        Ok(Some(self.get(&id).await?))
    }

    pub async fn complete(&self, id: &str, attempt: i64) -> DomainResult<()> {
        let now = now_iso();
        sqlx::query(
            "UPDATE jobs SET status = 'completed', completed_at = ?, lease_until = NULL WHERE id = ?",
        )
        .bind(&now)
        .bind(id)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        sqlx::query(
            "UPDATE job_attempts SET status = 'completed', completed_at = ?
             WHERE job_id = ? AND attempt_number = ?",
        )
        .bind(&now)
        .bind(id)
        .bind(attempt)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn fail_attempt(
        &self,
        id: &str,
        attempt: i64,
        error: &str,
        retry_at: Option<String>,
    ) -> DomainResult<JobStatus> {
        let now = now_iso();
        let next_status = match retry_at {
            Some(ref _when) => JobStatus::RetryWait,
            None => JobStatus::DeadLetter,
        };
        if let Some(when) = retry_at {
            sqlx::query(
                "UPDATE jobs SET status = 'retry_wait', scheduled_at = ?, lease_until = NULL, last_error = ?
                 WHERE id = ?",
            )
            .bind(when)
            .bind(error)
            .bind(id)
            .execute(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        } else {
            sqlx::query(
                "UPDATE jobs SET status = 'dead_letter', lease_until = NULL, last_error = ?, completed_at = ?
                 WHERE id = ?",
            )
            .bind(error)
            .bind(&now)
            .bind(id)
            .execute(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        }
        sqlx::query(
            "UPDATE job_attempts SET status = 'failed', completed_at = ?, error_message = ?
             WHERE job_id = ? AND attempt_number = ?",
        )
        .bind(&now)
        .bind(error)
        .bind(id)
        .bind(attempt)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(next_status)
    }

    /// Graceful app shutdown: transition all running jobs to `paused` and release leases.
    pub async fn pause_running_for_shutdown(&self) -> DomainResult<u64> {
        let res = sqlx::query(
            "UPDATE jobs SET status = 'paused', lease_until = NULL WHERE status = 'running'",
        )
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(res.rows_affected())
    }

    /// App launch recovery: recover `paused` jobs and any `running` jobs whose lease expired after a crash.
    pub async fn recover_unfinished(&self) -> DomainResult<u64> {
        let now = now_iso();
        let res = sqlx::query(
            "UPDATE jobs
             SET status = 'queued', lease_until = NULL, scheduled_at = ?
             WHERE status = 'paused'
                OR (status = 'running' AND (lease_until IS NULL OR lease_until <= ?))",
        )
        .bind(&now)
        .bind(&now)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(res.rows_affected())
    }

    /// Runtime reaper: re-queues ONLY `running` jobs whose lease has expired (leaves `paused` untouched).
    pub async fn recover_expired_leases(&self) -> DomainResult<u64> {
        let now = now_iso();
        let res = sqlx::query(
            "UPDATE jobs
             SET status = 'queued', lease_until = NULL, scheduled_at = ?
             WHERE status = 'running' AND (lease_until IS NULL OR lease_until <= ?)",
        )
        .bind(&now)
        .bind(&now)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(res.rows_affected())
    }

    pub async fn retry_manual(&self, id: &str) -> DomainResult<()> {
        let now = now_iso();
        sqlx::query(
            "UPDATE jobs SET status = 'queued', scheduled_at = ?, lease_until = NULL WHERE id = ?",
        )
        .bind(now)
        .bind(id)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn cancel(&self, id: &str) -> DomainResult<()> {
        sqlx::query(
            "UPDATE jobs SET status = 'cancelled', lease_until = NULL, completed_at = ?
             WHERE id = ? AND status NOT IN ('completed', 'cancelled')",
        )
        .bind(now_iso())
        .bind(id)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn status_counts(&self) -> DomainResult<JobCounts> {
        let row = sqlx::query(
            "SELECT
                SUM(CASE WHEN status = 'queued' THEN 1 ELSE 0 END) AS queued,
                SUM(CASE WHEN status = 'running' THEN 1 ELSE 0 END) AS running,
                SUM(CASE WHEN status = 'retry_wait' THEN 1 ELSE 0 END) AS retry_wait,
                SUM(CASE WHEN status = 'paused' THEN 1 ELSE 0 END) AS paused,
                SUM(CASE WHEN status = 'completed' THEN 1 ELSE 0 END) AS completed,
                SUM(CASE WHEN status = 'dead_letter' THEN 1 ELSE 0 END) AS dead_letter
             FROM jobs",
        )
        .fetch_one(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(JobCounts {
            queued: row.get::<Option<i64>, _>("queued").unwrap_or(0),
            running: row.get::<Option<i64>, _>("running").unwrap_or(0),
            retry_wait: row.get::<Option<i64>, _>("retry_wait").unwrap_or(0),
            paused: row.get::<Option<i64>, _>("paused").unwrap_or(0),
            completed: row.get::<Option<i64>, _>("completed").unwrap_or(0),
            dead_letter: row.get::<Option<i64>, _>("dead_letter").unwrap_or(0),
        })
    }
}

#[derive(Debug, Default, Clone)]
pub struct JobCounts {
    pub queued: i64,
    pub running: i64,
    pub retry_wait: i64,
    pub paused: i64,
    pub completed: i64,
    pub dead_letter: i64,
}

fn row_to_job(r: &sqlx::sqlite::SqliteRow) -> Job {
    Job {
        id: r.get("id"),
        job_type: r.get("job_type"),
        payload_json: r.get("payload_json"),
        status: r.get("status"),
        priority: r.get("priority"),
        attempts: r.get("attempts"),
        max_attempts: r.get("max_attempts"),
        scheduled_at: r.get("scheduled_at"),
        started_at: r.get("started_at"),
        completed_at: r.get("completed_at"),
        lease_until: r.get("lease_until"),
        last_error: r.get("last_error"),
        idempotency_key: r.get("idempotency_key"),
        created_at: r.get("created_at"),
    }
}

use crate::{map_sqlx_err, Database};
use domain::{
    new_id, normalize_email, now_iso, ConsentRecord, DomainResult, EligibilityCheck, Suppression,
};
use sqlx::Row;

#[derive(Clone)]
pub struct ComplianceRepo {
    db: Database,
}

impl ComplianceRepo {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub async fn add_suppression(
        &self,
        email: &str,
        reason: &str,
        source: Option<&str>,
    ) -> DomainResult<Suppression> {
        let normalized = normalize_email(email);
        let id = new_id();
        let now = now_iso();
        sqlx::query(
            "INSERT INTO suppressions (id, email_normalized, reason, source, created_at)
             VALUES (?, ?, ?, ?, ?)
             ON CONFLICT(email_normalized) DO UPDATE SET reason = excluded.reason",
        )
        .bind(&id)
        .bind(&normalized)
        .bind(reason)
        .bind(source)
        .bind(&now)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        let row = sqlx::query("SELECT * FROM suppressions WHERE email_normalized = ?")
            .bind(&normalized)
            .fetch_one(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        Ok(Suppression {
            id: row.get("id"),
            email_normalized: row.get("email_normalized"),
            reason: row.get("reason"),
            source: row.get("source"),
            created_at: row.get("created_at"),
        })
    }

    pub async fn is_suppressed(&self, email: &str) -> DomainResult<bool> {
        let normalized = normalize_email(email);
        let count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM suppressions WHERE email_normalized = ?")
                .bind(normalized)
                .fetch_one(self.db.pool())
                .await
                .map_err(map_sqlx_err)?;
        Ok(count > 0)
    }

    pub async fn list_suppressions(&self, limit: i64) -> DomainResult<Vec<Suppression>> {
        let rows = sqlx::query("SELECT * FROM suppressions ORDER BY created_at DESC LIMIT ?")
            .bind(limit)
            .fetch_all(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        Ok(rows
            .iter()
            .map(|r| Suppression {
                id: r.get("id"),
                email_normalized: r.get("email_normalized"),
                reason: r.get("reason"),
                source: r.get("source"),
                created_at: r.get("created_at"),
            })
            .collect())
    }

    pub async fn record_consent(&self, record: &ConsentRecord) -> DomainResult<ConsentRecord> {
        let normalized = normalize_email(&record.email);
        sqlx::query(
            "INSERT INTO consent_records (id, contact_id, email, jurisdiction, legal_basis, evidence, recorded_at, expires_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&record.id)
        .bind(&record.contact_id)
        .bind(&normalized)
        .bind(&record.jurisdiction)
        .bind(&record.legal_basis)
        .bind(&record.evidence)
        .bind(&record.recorded_at)
        .bind(&record.expires_at)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(record.clone())
    }

    pub async fn has_valid_consent(&self, email: &str) -> DomainResult<Option<ConsentRecord>> {
        let normalized = normalize_email(email);
        let now = now_iso();
        let row = sqlx::query(
            "SELECT * FROM consent_records
             WHERE email = ? AND (expires_at IS NULL OR expires_at > ?)
             ORDER BY recorded_at DESC LIMIT 1",
        )
        .bind(normalized)
        .bind(now)
        .fetch_optional(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(row.map(|r| ConsentRecord {
            id: r.get("id"),
            contact_id: r.get("contact_id"),
            email: r.get("email"),
            jurisdiction: r.get("jurisdiction"),
            legal_basis: r.get("legal_basis"),
            evidence: r.get("evidence"),
            recorded_at: r.get("recorded_at"),
            expires_at: r.get("expires_at"),
        }))
    }

    pub async fn record_eligibility_check(&self, check: &EligibilityCheck) -> DomainResult<()> {
        sqlx::query(
            "INSERT INTO eligibility_checks (id, contact_id, campaign_id, result, jurisdiction, legal_basis, reason, checked_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&check.id)
        .bind(&check.contact_id)
        .bind(&check.campaign_id)
        .bind(&check.result)
        .bind(&check.jurisdiction)
        .bind(&check.legal_basis)
        .bind(&check.reason)
        .bind(&check.checked_at)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(())
    }
}

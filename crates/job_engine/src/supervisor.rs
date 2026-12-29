use crate::{job_types, next_retry_at};
use async_trait::async_trait;
use database::{Database, JobRepo};
use domain::{DomainResult, Job, JobStatus, WorkerConfig, WorkerStatusSnapshot};
use notifications::{events, EventBus};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{Mutex, Semaphore};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

#[async_trait]
pub trait JobHandler: Send + Sync {
    async fn execute(&self, job: &Job) -> DomainResult<()>;
}

/// App-open-only Tokio background supervisor backed by SQLite durable jobs.
/// Stops cleanly on app exit and recovers unfinished jobs on reopen.
pub struct JobSupervisor {
    repo: JobRepo,
    bus: EventBus,
    config: WorkerConfig,
    handlers: Arc<HashMap<String, Arc<dyn JobHandler>>>,
    global_paused: Arc<AtomicBool>,
    sending_paused: Arc<AtomicBool>,
    discovery_paused: Arc<AtomicBool>,
    running: Arc<AtomicBool>,
    cancel: CancellationToken,
    loop_handle: Mutex<Option<JoinHandle<()>>>,
    lease_seconds: i64,
}

impl JobSupervisor {
    pub fn new(db: Database, bus: EventBus, config: WorkerConfig) -> Self {
        Self {
            repo: JobRepo::new(db),
            bus,
            config,
            handlers: Arc::new(HashMap::new()),
            global_paused: Arc::new(AtomicBool::new(false)),
            sending_paused: Arc::new(AtomicBool::new(false)),
            discovery_paused: Arc::new(AtomicBool::new(false)),
            running: Arc::new(AtomicBool::new(false)),
            cancel: CancellationToken::new(),
            loop_handle: Mutex::new(None),
            lease_seconds: 120,
        }
    }

    pub fn register_handler(&mut self, job_type: impl Into<String>, handler: Arc<dyn JobHandler>) {
        if let Some(map) = Arc::get_mut(&mut self.handlers) {
            map.insert(job_type.into(), handler);
        }
    }

    pub async fn enqueue(
        &self,
        job_type: &str,
        payload: serde_json::Value,
        priority: i64,
        max_attempts: i64,
        idempotency_key: Option<&str>,
    ) -> DomainResult<(Job, bool)> {
        let (job, created) = self
            .repo
            .enqueue(job_type, payload, priority, max_attempts, idempotency_key)
            .await?;
        if created {
            self.bus.emit(
                events::JOB_CREATED,
                serde_json::json!({ "job_id": job.id, "job_type": job.job_type }),
            );
        }
        Ok((job, created))
    }

    /// Starts the supervisor: recovers unfinished jobs and begins polling within memory-safe concurrency bounds.
    pub async fn start(&self) -> DomainResult<u64> {
        let recovered = self.repo.recover_unfinished().await?;
        if recovered > 0 {
            tracing::info!(recovered, "recovered unfinished jobs from SQLite");
        }
        if self.running.swap(true, Ordering::SeqCst) {
            return Ok(recovered);
        }

        let repo = self.repo.clone();
        let bus = self.bus.clone();
        let handlers = self.handlers.clone();
        let global_paused = self.global_paused.clone();
        let sending_paused = self.sending_paused.clone();
        let discovery_paused = self.discovery_paused.clone();
        let cancel = self.cancel.clone();
        let lease_seconds = self.lease_seconds;
        let max_concurrent = (self.config.discovery_concurrency
            + self.config.crawl_concurrency
            + self.config.research_concurrency
            + self.config.contact_concurrency
            + self.config.verification_concurrency
            + self.config.ai_concurrency
            + self.config.send_concurrency)
            .max(1);
        let semaphore = Arc::new(Semaphore::new(max_concurrent));

        let handle = tokio::spawn(async move {
            let mut ticks: u64 = 0;
            loop {
                tokio::select! {
                    _ = cancel.cancelled() => {
                        tracing::info!("job supervisor cancellation received");
                        break;
                    }
                    _ = tokio::time::sleep(Duration::from_millis(750)) => {}
                }

                // Periodically recover any running jobs whose leases expired (e.g. hung network/AI call)
                ticks = ticks.wrapping_add(1);
                if ticks.is_multiple_of(40) {
                    if let Ok(reaped) = repo.recover_expired_leases().await {
                        if reaped > 0 {
                            tracing::warn!(reaped, "re-queued jobs with expired leases");
                        }
                    }
                }

                if global_paused.load(Ordering::SeqCst) {
                    continue;
                }

                let Ok(permit) = semaphore.clone().try_acquire_owned() else {
                    continue;
                };

                let mut exclude: Vec<&str> = Vec::new();
                if sending_paused.load(Ordering::SeqCst) {
                    exclude.push(job_types::JOB_EMAIL_SEND);
                    exclude.push(job_types::JOB_FOLLOW_UP);
                }
                if discovery_paused.load(Ordering::SeqCst) {
                    exclude.push(job_types::JOB_DISCOVERY);
                    exclude.push(job_types::JOB_CRAWL);
                }

                match repo.claim_next(lease_seconds, &exclude).await {
                    Ok(Some(job)) => {
                        let repo_c = repo.clone();
                        let bus_c = bus.clone();
                        let handlers_c = handlers.clone();
                        let cancel_c = cancel.clone();
                        tokio::spawn(async move {
                            let _permit = permit;
                            bus_c.emit(
                                events::JOB_STARTED,
                                serde_json::json!({ "job_id": job.id, "job_type": job.job_type }),
                            );
                            if cancel_c.is_cancelled() {
                                let _ = repo_c.pause_running_for_shutdown().await;
                                return;
                            }
                            let result = match handlers_c.get(&job.job_type) {
                                Some(h) => {
                                    match tokio::time::timeout(
                                        Duration::from_secs(110),
                                        h.execute(&job),
                                    )
                                    .await
                                    {
                                        Ok(r) => r,
                                        Err(_) => Err(domain::DomainError::Provider(format!(
                                            "job '{}' timed out after 110s",
                                            job.job_type
                                        ))),
                                    }
                                }
                                None => Err(domain::DomainError::Validation(format!(
                                    "no handler registered for job_type '{}'",
                                    job.job_type
                                ))),
                            };
                            match result {
                                Ok(()) => {
                                    let _ = repo_c.complete(&job.id, job.attempts).await;
                                    bus_c.emit(
                                        events::JOB_COMPLETED,
                                        serde_json::json!({ "job_id": job.id, "job_type": job.job_type }),
                                    );
                                }
                                Err(err) => {
                                    let msg = err.to_string();
                                    // Never blindly retry ambiguous email send timeouts!
                                    let is_ambiguous = matches!(err, domain::DomainError::ReconciliationRequired(_));
                                    let retry_at = if !is_ambiguous && job.attempts < job.max_attempts {
                                        Some(next_retry_at(job.attempts, 5, 300).to_rfc3339())
                                    } else {
                                        None
                                    };
                                    let next = repo_c
                                        .fail_attempt(&job.id, job.attempts, &msg, retry_at)
                                        .await
                                        .unwrap_or(JobStatus::DeadLetter);
                                    bus_c.emit(
                                        events::JOB_FAILED,
                                        serde_json::json!({
                                            "job_id": job.id,
                                            "job_type": job.job_type,
                                            "status": next.as_str(),
                                            "error": msg
                                        }),
                                    );
                                }
                            }
                        });
                    }
                    Ok(None) => drop(permit),
                    Err(err) => {
                        drop(permit);
                        tracing::warn!(error = %err, "failed claiming next job");
                    }
                }
            }
        });

        *self.loop_handle.lock().await = Some(handle);
        Ok(recovered)
    }

    pub fn pause_all(&self) {
        self.global_paused.store(true, Ordering::SeqCst);
        self.bus
            .emit(events::SYSTEM_PAUSED, serde_json::json!({ "scope": "all" }));
    }

    pub fn resume_all(&self) {
        self.global_paused.store(false, Ordering::SeqCst);
        self.bus
            .emit(events::SYSTEM_RESUMED, serde_json::json!({ "scope": "all" }));
    }

    pub fn pause_sending(&self) {
        self.sending_paused.store(true, Ordering::SeqCst);
        self.bus
            .emit(events::SYSTEM_PAUSED, serde_json::json!({ "scope": "sending" }));
    }

    pub fn resume_sending(&self) {
        self.sending_paused.store(false, Ordering::SeqCst);
        self.bus
            .emit(events::SYSTEM_RESUMED, serde_json::json!({ "scope": "sending" }));
    }

    pub fn pause_discovery(&self) {
        self.discovery_paused.store(true, Ordering::SeqCst);
        self.bus
            .emit(events::SYSTEM_PAUSED, serde_json::json!({ "scope": "discovery" }));
    }

    pub fn resume_discovery(&self) {
        self.discovery_paused.store(false, Ordering::SeqCst);
        self.bus
            .emit(events::SYSTEM_RESUMED, serde_json::json!({ "scope": "discovery" }));
    }

    pub fn is_global_paused(&self) -> bool {
        self.global_paused.load(Ordering::SeqCst)
    }

    pub fn is_sending_paused(&self) -> bool {
        self.sending_paused.load(Ordering::SeqCst)
    }

    pub fn is_discovery_paused(&self) -> bool {
        self.discovery_paused.load(Ordering::SeqCst)
    }

    pub fn cancel_token(&self) -> CancellationToken {
        self.cancel.clone()
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    /// Graceful shutdown invoked when the user quits the desktop application.
    pub async fn shutdown(&self) -> DomainResult<u64> {
        self.global_paused.store(true, Ordering::SeqCst);
        self.cancel.cancel();
        if let Some(handle) = self.loop_handle.lock().await.take() {
            let _ = tokio::time::timeout(Duration::from_secs(5), handle).await;
        }
        self.running.store(false, Ordering::SeqCst);
        let paused = self.repo.pause_running_for_shutdown().await?;
        tracing::info!(paused, "job supervisor shut down safely");
        Ok(paused)
    }

    pub async fn status_snapshot(&self) -> DomainResult<WorkerStatusSnapshot> {
        let counts = self.repo.status_counts().await?;
        Ok(WorkerStatusSnapshot {
            running: self.is_running(),
            global_paused: self.is_global_paused(),
            sending_paused: self.is_sending_paused(),
            discovery_paused: self.is_discovery_paused(),
            queued_count: counts.queued,
            running_count: counts.running,
            retry_wait_count: counts.retry_wait,
            dead_letter_count: counts.dead_letter,
            paused_count: counts.paused,
            completed_count: counts.completed,
            concurrency: self.config.clone(),
        })
    }
}

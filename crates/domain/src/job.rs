use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    Queued,
    Running,
    RetryWait,
    Paused,
    Completed,
    DeadLetter,
    Cancelled,
}

impl JobStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::RetryWait => "retry_wait",
            Self::Paused => "paused",
            Self::Completed => "completed",
            Self::DeadLetter => "dead_letter",
            Self::Cancelled => "cancelled",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Job {
    pub id: String,
    pub job_type: String,
    pub payload_json: String,
    pub status: String,
    pub priority: i64,
    pub attempts: i64,
    pub max_attempts: i64,
    pub scheduled_at: String,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
    pub lease_until: Option<String>,
    pub last_error: Option<String>,
    pub idempotency_key: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkerConfig {
    pub discovery_concurrency: usize,
    pub crawl_concurrency: usize,
    pub research_concurrency: usize,
    pub contact_concurrency: usize,
    pub verification_concurrency: usize,
    pub ai_concurrency: usize,
    pub browser_concurrency: usize,
    pub send_concurrency: usize,
    pub inbox_concurrency: usize,
}

impl Default for WorkerConfig {
    /// Polite, rate-limit-friendly defaults tuned for 16 GB Apple M-series Pro Mac mini.
    /// Low concurrency avoids HTTP 403/429 blocks and keeps RAM cool.
    fn default() -> Self {
        Self {
            discovery_concurrency: 1,
            crawl_concurrency: 2,
            research_concurrency: 1,
            contact_concurrency: 1,
            verification_concurrency: 1,
            ai_concurrency: 1,
            browser_concurrency: 1,
            send_concurrency: 1,
            inbox_concurrency: 1,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkerStatusSnapshot {
    pub running: bool,
    pub global_paused: bool,
    pub sending_paused: bool,
    pub discovery_paused: bool,
    pub queued_count: i64,
    pub running_count: i64,
    pub retry_wait_count: i64,
    pub dead_letter_count: i64,
    pub paused_count: i64,
    pub completed_count: i64,
    pub concurrency: WorkerConfig,
}

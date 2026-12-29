use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardSummary {
    pub new_leads: i64,
    pub companies_researched: i64,
    pub qualified_opportunities: i64,
    pub pending_approvals: i64,
    pub emails_sent: i64,
    pub replies_received: i64,
    pub positive_replies: i64,
    pub meetings_booked: i64,
    pub active_campaigns: i64,
    pub failed_jobs: i64,
    pub email_accounts_ready: i64,
    pub email_accounts_total: i64,
    pub suppressed_contacts: i64,
    pub global_paused: bool,
    pub sending_paused: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivityFeedItem {
    pub id: String,
    pub action: String,
    pub entity_type: Option<String>,
    pub entity_id: Option<String>,
    pub details_json: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineMetric {
    pub stage: String,
    pub deal_count: i64,
    pub total_value_usd: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CampaignMetric {
    pub campaign_id: String,
    pub name: String,
    pub targets_count: i64,
    pub sent_count: i64,
    pub bounced_count: i64,
    pub reply_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemHealth {
    pub database_ok: bool,
    pub wal_mode: bool,
    pub app_data_dir: String,
    pub memory_budget_gb: f64,
    pub memory_used_mb: Option<u64>,
    pub memory_total_mb: Option<u64>,
    pub memory_pressure: String,
    pub workers_running: bool,
    pub global_paused: bool,
    pub sending_paused: bool,
    pub local_ai_enabled: bool,
    pub playwright_available: bool,
    pub uptime_seconds: u64,
}

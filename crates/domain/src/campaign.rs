use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Campaign {
    pub id: String,
    pub name: String,
    pub status: String,
    pub service_id: Option<String>,
    pub sender_account_id: Option<String>,
    pub target_country: Option<String>,
    pub target_industry: Option<String>,
    pub settings_json: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CampaignTarget {
    pub id: String,
    pub campaign_id: String,
    pub contact_id: String,
    pub status: String,
    pub approved_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmailTemplate {
    pub id: String,
    pub name: String,
    pub subject: Option<String>,
    pub html_body: Option<String>,
    pub text_body: Option<String>,
    pub version: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Sequence {
    pub id: String,
    pub campaign_id: String,
    pub name: String,
    pub active: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SequenceStep {
    pub id: String,
    pub sequence_id: String,
    pub step_order: i64,
    pub action_type: String,
    pub delay_seconds: i64,
    pub configuration_json: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SequenceEnrollment {
    pub id: String,
    pub sequence_id: String,
    pub contact_id: String,
    pub current_step: i64,
    pub status: String,
    pub next_execution_at: Option<String>,
    pub created_at: String,
}

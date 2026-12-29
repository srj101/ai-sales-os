use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MailboxReadiness {
    Disconnected,
    ConfigurationIncomplete,
    Configured,
    Ready,
    Degraded,
    Blocked,
}

impl MailboxReadiness {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Disconnected => "disconnected",
            Self::ConfigurationIncomplete => "configuration_incomplete",
            Self::Configured => "configured",
            Self::Ready => "ready",
            Self::Degraded => "degraded",
            Self::Blocked => "blocked",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmailAccount {
    pub id: String,
    pub email_address: String,
    pub provider_type: String,
    pub auth_type: String,
    pub keychain_reference: Option<String>,
    pub smtp_host: Option<String>,
    pub smtp_port: Option<i64>,
    pub imap_host: Option<String>,
    pub imap_port: Option<i64>,
    pub status: String,
    pub daily_limit: Option<i64>,
    pub last_successful_send: Option<String>,
    pub last_sync_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DomainRecord {
    pub id: String,
    pub domain_name: String,
    pub status: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsCheck {
    pub id: String,
    pub domain_id: String,
    pub record_type: String,
    pub record_name: Option<String>,
    pub expected_value: Option<String>,
    pub observed_value: Option<String>,
    pub status: String,
    pub checked_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutboundMessage {
    pub id: String,
    pub campaign_id: Option<String>,
    pub contact_id: String,
    pub account_id: String,
    pub subject: Option<String>,
    pub html_body: Option<String>,
    pub text_body: Option<String>,
    pub status: String,
    pub approved_version_hash: Option<String>,
    pub approved_at: Option<String>,
    pub scheduled_at: Option<String>,
    pub sent_at: Option<String>,
    pub provider_message_id: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SendAttempt {
    pub id: String,
    pub message_id: String,
    pub attempt_number: i64,
    pub status: String,
    pub started_at: String,
    pub completed_at: Option<String>,
    pub provider_response: Option<String>,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SendResult {
    pub provider_message_id: Option<String>,
    pub status: SendOutcome,
    pub provider_response: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SendOutcome {
    Accepted,
    TemporaryFailure,
    PermanentFailure,
    AmbiguousTimeout,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmailThread {
    pub id: String,
    pub contact_id: Option<String>,
    pub provider_thread_id: Option<String>,
    pub subject: Option<String>,
    pub last_message_at: Option<String>,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InboundMessage {
    pub id: String,
    pub thread_id: String,
    pub provider_message_id: String,
    pub sender: Option<String>,
    pub recipient: Option<String>,
    pub subject: Option<String>,
    pub body_text: Option<String>,
    pub body_html: Option<String>,
    pub received_at: String,
    pub classification: Option<String>,
    pub classification_confidence: Option<f64>,
    pub requires_review: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ReplyCategory {
    Interested,
    MeetingRequest,
    PricingQuestion,
    TechnicalQuestion,
    NotInterested,
    Unsubscribe,
    OutOfOffice,
    Bounce,
    Referral,
    Unknown,
}

impl ReplyCategory {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Interested => "interested",
            Self::MeetingRequest => "meeting_request",
            Self::PricingQuestion => "pricing_question",
            Self::TechnicalQuestion => "technical_question",
            Self::NotInterested => "not_interested",
            Self::Unsubscribe => "unsubscribe",
            Self::OutOfOffice => "out_of_office",
            Self::Bounce => "bounce",
            Self::Referral => "referral",
            Self::Unknown => "unknown",
        }
    }

    pub fn should_stop_sequence(&self) -> bool {
        matches!(
            self,
            Self::Interested
                | Self::MeetingRequest
                | Self::PricingQuestion
                | Self::TechnicalQuestion
                | Self::NotInterested
                | Self::Unsubscribe
                | Self::Bounce
                | Self::Referral
        )
    }

    pub fn should_suppress(&self) -> bool {
        matches!(self, Self::Unsubscribe | Self::Bounce)
    }
}

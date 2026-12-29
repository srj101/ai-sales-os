use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Contact {
    pub id: String,
    pub company_id: String,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub full_name: Option<String>,
    pub job_title: Option<String>,
    pub seniority: Option<String>,
    pub email: Option<String>,
    pub email_status: Option<String>,
    pub phone: Option<String>,
    pub linkedin_url: Option<String>,
    pub country: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmailVerificationRecord {
    pub id: String,
    pub contact_id: String,
    pub email: String,
    pub status: String,
    pub provider: Option<String>,
    pub checked_at: String,
    pub details_json: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EmailVerificationStatus {
    Verified,
    Invalid,
    Disposable,
    RiskyCatchAll,
    Unverified,
}

impl EmailVerificationStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Verified => "verified",
            Self::Invalid => "invalid",
            Self::Disposable => "disposable",
            Self::RiskyCatchAll => "risky_catch_all",
            Self::Unverified => "unverified",
        }
    }
}

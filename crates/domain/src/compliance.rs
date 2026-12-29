use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Jurisdiction {
    UsCanSpam,
    UkPecrGdpr,
    CanadaCasl,
    AustraliaSpamAct,
    EuGdpr,
    Other,
}

impl Jurisdiction {
    pub fn from_country(country: Option<&str>) -> Self {
        match country.map(|c| c.trim().to_ascii_lowercase()).as_deref() {
            Some("us" | "usa" | "united states" | "united states of america") => Self::UsCanSpam,
            Some("uk" | "gb" | "united kingdom" | "great britain") => Self::UkPecrGdpr,
            Some("ca" | "canada") => Self::CanadaCasl,
            Some("au" | "australia") => Self::AustraliaSpamAct,
            Some(
                "de" | "germany" | "deutschland"
                | "fr" | "france"
                | "nl" | "netherlands"
                | "es" | "spain" | "españa"
                | "it" | "italy" | "italia"
                | "se" | "sweden"
                | "no" | "norway"
                | "dk" | "denmark"
                | "fi" | "finland"
                | "ie" | "ireland"
                | "pl" | "poland"
                | "pt" | "portugal"
                | "at" | "austria" | "österreich"
                | "be" | "belgium"
                | "eu" | "cz" | "czechia" | "gr" | "greece" | "hu" | "hungary" | "ro" | "romania",
            ) => Self::EuGdpr,
            _ => Self::Other,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::UsCanSpam => "us_can_spam",
            Self::UkPecrGdpr => "uk_pecr_gdpr",
            Self::CanadaCasl => "canada_casl",
            Self::AustraliaSpamAct => "australia_spam_act",
            Self::EuGdpr => "eu_gdpr",
            Self::Other => "other",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConsentRecord {
    pub id: String,
    pub contact_id: Option<String>,
    pub email: String,
    pub jurisdiction: Option<String>,
    pub legal_basis: Option<String>,
    pub evidence: Option<String>,
    pub recorded_at: String,
    pub expires_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Suppression {
    pub id: String,
    pub email_normalized: String,
    pub reason: String,
    pub source: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EligibilityCheck {
    pub id: String,
    pub contact_id: String,
    pub campaign_id: Option<String>,
    pub result: String,
    pub jurisdiction: Option<String>,
    pub legal_basis: Option<String>,
    pub reason: Option<String>,
    pub checked_at: String,
}

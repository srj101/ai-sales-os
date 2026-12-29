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
        let Some(raw) = country else {
            return Self::Other;
        };
        let cleaned = raw.trim().to_ascii_lowercase();
        let match_token = |tok: &str| -> Self {
            match tok.trim() {
                "us" | "usa" | "united states" | "united states of america" => Self::UsCanSpam,
                "uk" | "gb" | "united kingdom" | "great britain" => Self::UkPecrGdpr,
                "ca" | "canada" => Self::CanadaCasl,
                "au" | "australia" => Self::AustraliaSpamAct,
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
                | "eu" | "cz" | "czechia" | "gr" | "greece" | "hu" | "hungary" | "ro" | "romania" => {
                    Self::EuGdpr
                }
                _ => Self::Other,
            }
        };
        let direct = match_token(&cleaned);
        if direct != Self::Other {
            return direct;
        }
        // Handle "Fremont, US" or "Austin, USA"
        if let Some(after_comma) = cleaned.rsplit(',').next() {
            let from_comma = match_token(after_comma);
            if from_comma != Self::Other {
                return from_comma;
            }
        }
        // Handle "Sora (FR)"
        if let (Some(l), Some(r)) = (cleaned.rfind('('), cleaned.rfind(')')) {
            if r > l + 1 {
                let from_paren = match_token(&cleaned[l + 1..r]);
                if from_paren != Self::Other {
                    return from_paren;
                }
            }
        }
        Self::Other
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_full_names_city_prefixes_and_parens() {
        assert_eq!(Jurisdiction::from_country(Some("Fremont, US")), Jurisdiction::UsCanSpam);
        assert_eq!(Jurisdiction::from_country(Some("Austin, USA")), Jurisdiction::UsCanSpam);
        assert_eq!(Jurisdiction::from_country(Some("Sora (FR)")), Jurisdiction::EuGdpr);
        assert_eq!(Jurisdiction::from_country(Some("Finland")), Jurisdiction::EuGdpr);
        assert_eq!(Jurisdiction::from_country(Some("Sweden")), Jurisdiction::EuGdpr);
        assert_eq!(Jurisdiction::from_country(Some("Spain")), Jurisdiction::EuGdpr);
        assert_eq!(Jurisdiction::from_country(Some("Canada")), Jurisdiction::CanadaCasl);
        assert_eq!(Jurisdiction::from_country(Some("United Kingdom")), Jurisdiction::UkPecrGdpr);
        assert_eq!(Jurisdiction::from_country(Some("CH")), Jurisdiction::Other);
    }
}

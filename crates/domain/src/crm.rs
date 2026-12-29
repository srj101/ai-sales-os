use crate::{DomainError, DomainResult};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DealStage {
    NewLead,
    Researched,
    Approved,
    Contacted,
    Responded,
    Interested,
    DiscoveryCall,
    Proposal,
    Negotiation,
    Won,
    Lost,
}

impl DealStage {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::NewLead => "new_lead",
            Self::Researched => "researched",
            Self::Approved => "approved",
            Self::Contacted => "contacted",
            Self::Responded => "responded",
            Self::Interested => "interested",
            Self::DiscoveryCall => "discovery_call",
            Self::Proposal => "proposal",
            Self::Negotiation => "negotiation",
            Self::Won => "won",
            Self::Lost => "lost",
        }
    }

    pub fn parse(value: &str) -> DomainResult<Self> {
        match value {
            "new_lead" => Ok(Self::NewLead),
            "researched" => Ok(Self::Researched),
            "approved" => Ok(Self::Approved),
            "contacted" => Ok(Self::Contacted),
            "responded" => Ok(Self::Responded),
            "interested" => Ok(Self::Interested),
            "discovery_call" => Ok(Self::DiscoveryCall),
            "proposal" => Ok(Self::Proposal),
            "negotiation" => Ok(Self::Negotiation),
            "won" => Ok(Self::Won),
            "lost" => Ok(Self::Lost),
            other => Err(DomainError::Validation(format!("unknown deal stage: {other}"))),
        }
    }

    pub fn can_transition_to(&self, next: DealStage) -> bool {
        if *self == next {
            return true;
        }
        if matches!(self, Self::Won) {
            return false;
        }
        if matches!(next, Self::Lost) {
            return true;
        }
        if matches!(self, Self::Lost) {
            return matches!(next, Self::NewLead | Self::Interested);
        }
        true
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Deal {
    pub id: String,
    pub company_id: String,
    pub contact_id: Option<String>,
    pub opportunity_id: Option<String>,
    pub title: String,
    pub stage: String,
    pub value_usd: Option<f64>,
    pub probability: Option<f64>,
    pub expected_close_date: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
    pub entity_type: Option<String>,
    pub entity_id: Option<String>,
    pub due_at: Option<String>,
    pub status: String,
    pub priority: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Note {
    pub id: String,
    pub entity_type: String,
    pub entity_id: String,
    pub content: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Meeting {
    pub id: String,
    pub deal_id: Option<String>,
    pub contact_id: Option<String>,
    pub title: String,
    pub scheduled_at: String,
    pub duration_minutes: i64,
    pub meeting_url: Option<String>,
    pub status: String,
    pub notes: Option<String>,
    pub created_at: String,
}

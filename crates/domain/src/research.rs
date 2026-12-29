use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceType {
    VerifiedObservation,
    AiHypothesis,
}

impl EvidenceType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::VerifiedObservation => "verified_observation",
            Self::AiHypothesis => "ai_hypothesis",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResearchReport {
    pub id: String,
    pub company_id: String,
    pub status: String,
    pub summary: Option<String>,
    pub business_model: Option<String>,
    pub products_json: Option<String>,
    pub technology_json: Option<String>,
    pub growth_signals_json: Option<String>,
    pub pain_points_json: Option<String>,
    pub research_version: i64,
    pub created_at: String,
    pub completed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResearchEvidence {
    pub id: String,
    pub report_id: String,
    pub finding_type: String,
    pub statement: String,
    pub source_url: String,
    pub excerpt: Option<String>,
    pub confidence: Option<f64>,
    pub evidence_type: String,
    pub captured_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Opportunity {
    pub id: String,
    pub company_id: String,
    pub service_id: String,
    pub title: String,
    pub problem_hypothesis: Option<String>,
    pub proposed_solution: Option<String>,
    pub relevance_score: f64,
    pub evidence_score: f64,
    pub estimated_value: Option<String>,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvidenceClaim {
    pub url: String,
    pub observation: String,
    pub evidence_type: EvidenceType,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpportunityAssessment {
    pub service: String,
    pub problem_hypothesis: String,
    pub evidence: Vec<EvidenceClaim>,
    pub proposed_solution: String,
    pub confidence: f64,
    pub requires_human_review: bool,
}

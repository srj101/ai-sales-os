use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoverySource {
    pub id: String,
    pub name: String,
    pub source_type: String,
    pub configuration_json: Option<String>,
    pub enabled: bool,
    pub last_run_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveryRun {
    pub id: String,
    pub source_id: Option<String>,
    pub status: String,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
    pub records_found: i64,
    pub records_imported: i64,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredCompany {
    pub name: String,
    pub website: Option<String>,
    pub description: Option<String>,
    pub industry: Option<String>,
    pub country: Option<String>,
    pub city: Option<String>,
    pub employee_range: Option<String>,
    pub source_url: Option<String>,
    pub source_type: String,
    pub evidence_json: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Company {
    pub id: String,
    pub name: String,
    pub normalized_name: String,
    pub website: Option<String>,
    pub primary_domain: Option<String>,
    pub description: Option<String>,
    pub industry: Option<String>,
    pub country: Option<String>,
    pub city: Option<String>,
    pub employee_range: Option<String>,
    pub company_type: Option<String>,
    pub linkedin_url: Option<String>,
    pub phone: Option<String>,
    pub primary_email: Option<String>,
    pub collection_source: Option<String>,
    pub business_summary: Option<String>,
    pub pain_point: Option<String>,
    pub pitch_summary: Option<String>,
    pub buyer_reason: Option<String>,
    pub source_status: String,
    pub lead_score: f64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveryRequest {
    pub source_id: Option<String>,
    pub query: String,
    pub location: Option<String>,
    pub limit: usize,
}

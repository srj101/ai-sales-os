use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgencyProfile {
    pub id: String,
    pub name: String,
    pub website: Option<String>,
    pub description: Option<String>,
    pub positioning: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ServiceCategory {
    AiAgentsAutomation,
    CustomSoftwareSaas,
    WebMobileApps,
    AiIntegrationLlm,
    DataEngineeringApis,
    WebScrapingAnalytics,
}

impl ServiceCategory {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::AiAgentsAutomation => "ai_agents_automation",
            Self::CustomSoftwareSaas => "custom_software_saas",
            Self::WebMobileApps => "web_mobile_apps",
            Self::AiIntegrationLlm => "ai_integration_llm",
            Self::DataEngineeringApis => "data_engineering_apis",
            Self::WebScrapingAnalytics => "web_scraping_analytics",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceOffering {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: Option<String>,
    pub ideal_customer_profile: Option<String>,
    pub pricing_guidance: Option<String>,
    pub proof_points_json: Option<String>,
    pub active: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceCriteria {
    pub id: String,
    pub service_id: String,
    pub industry: Option<String>,
    pub company_size_min: Option<i64>,
    pub company_size_max: Option<i64>,
    pub required_signals_json: Option<String>,
    pub excluded_signals_json: Option<String>,
}

use crate::state::AppState;
use domain::{
    Company, Contact, DiscoveryRun, DiscoverySource, EmailVerificationRecord, Opportunity,
    ResearchEvidence, ResearchReport,
};
use tauri::State;

#[tauri::command]
pub async fn list_discovery_sources(
    state: State<'_, AppState>,
) -> Result<Vec<DiscoverySource>, String> {
    state
        .services
        .list_discovery_sources()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn save_discovery_source(
    id: Option<String>,
    name: String,
    source_type: String,
    configuration_json: String,
    api_key: Option<String>,
    enabled: bool,
    state: State<'_, AppState>,
) -> Result<DiscoverySource, String> {
    state
        .services
        .save_discovery_source(id, name, source_type, configuration_json, api_key, enabled)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn toggle_discovery_source(
    id: String,
    enabled: bool,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state
        .services
        .toggle_discovery_source(&id, enabled)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn delete_discovery_source(
    id: String,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state
        .services
        .delete_discovery_source(&id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn run_discovery_now(state: State<'_, AppState>) -> Result<usize, String> {
    state
        .services
        .run_discovery_now()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_discovery_interval_secs(state: State<'_, AppState>) -> Result<u64, String> {
    Ok(state.services.get_discovery_interval_secs())
}

#[tauri::command]
pub async fn set_discovery_interval_secs(
    seconds: u64,
    state: State<'_, AppState>,
) -> Result<u64, String> {
    state
        .services
        .set_discovery_interval_secs(seconds)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_discovery_market_status(
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let (market, industry, regions, cursor) = state.services.get_discovery_market_status();
    Ok(serde_json::json!({
        "next_market": market,
        "next_industry": industry,
        "regions": regions,
        "cursor": cursor,
    }))
}

#[tauri::command]
pub async fn set_discovery_regions(
    regions: Vec<String>,
    state: State<'_, AppState>,
) -> Result<Vec<String>, String> {
    state
        .services
        .set_discovery_regions(regions)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_discovery_runs(
    limit: Option<i64>,
    state: State<'_, AppState>,
) -> Result<Vec<DiscoveryRun>, String> {
    state
        .services
        .list_discovery_runs(limit.unwrap_or(25))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_research_evidence(
    report_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<ResearchEvidence>, String> {
    state
        .services
        .list_research_evidence(&report_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn add_contact(
    company_id: String,
    full_name: String,
    job_title: Option<String>,
    email: Option<String>,
    country: Option<String>,
    state: State<'_, AppState>,
) -> Result<Contact, String> {
    state
        .services
        .add_contact(company_id, full_name, job_title, email, country)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn discover_contacts_from_website(
    company_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<Contact>, String> {
    state
        .services
        .discover_contacts_from_website(&company_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn import_companies_csv(
    csv_content: String,
    state: State<'_, AppState>,
) -> Result<(usize, usize), String> {
    state
        .services
        .import_companies_csv(&csv_content)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn import_companies_xlsx(
    file_path: String,
    state: State<'_, AppState>,
) -> Result<(usize, usize), String> {
    state
        .services
        .import_companies_xlsx(&file_path)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_companies(
    limit: Option<i64>,
    offset: Option<i64>,
    state: State<'_, AppState>,
) -> Result<Vec<Company>, String> {
    state
        .services
        .list_companies(limit.unwrap_or(50), offset.unwrap_or(0))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_company(id: String, state: State<'_, AppState>) -> Result<Company, String> {
    state
        .services
        .get_company(&id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn search_companies(
    query: String,
    limit: Option<i64>,
    state: State<'_, AppState>,
) -> Result<Vec<Company>, String> {
    state
        .services
        .search_companies(&query, limit.unwrap_or(25))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn merge_companies(
    canonical_id: String,
    duplicate_id: String,
    state: State<'_, AppState>,
) -> Result<Company, String> {
    state
        .services
        .merge_companies(&canonical_id, &duplicate_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn start_company_research(
    company_id: String,
    state: State<'_, AppState>,
) -> Result<String, String> {
    state
        .services
        .start_company_research(&company_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_research_report(
    company_id: String,
    state: State<'_, AppState>,
) -> Result<Option<ResearchReport>, String> {
    state
        .services
        .get_research_report(&company_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_opportunities(
    limit: Option<i64>,
    state: State<'_, AppState>,
) -> Result<Vec<Opportunity>, String> {
    state
        .services
        .list_opportunities(limit.unwrap_or(50))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn approve_opportunity(id: String, state: State<'_, AppState>) -> Result<(), String> {
    state
        .services
        .approve_opportunity(&id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_contacts(
    company_id: Option<String>,
    limit: Option<i64>,
    state: State<'_, AppState>,
) -> Result<Vec<Contact>, String> {
    state
        .services
        .list_contacts(company_id.as_deref(), limit.unwrap_or(100))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_curated_leads(
    limit: Option<i64>,
    state: State<'_, AppState>,
) -> Result<Vec<application::CuratedLead>, String> {
    state
        .services
        .list_curated_leads(limit.unwrap_or(200))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn verify_contact_email(
    contact_id: String,
    email: String,
    state: State<'_, AppState>,
) -> Result<EmailVerificationRecord, String> {
    state
        .services
        .verify_contact_email(&contact_id, &email)
        .await
        .map_err(|e| e.to_string())
}

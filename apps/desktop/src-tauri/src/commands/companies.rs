use crate::state::AppState;
use domain::{Company, Contact, EmailVerificationRecord, Opportunity, ResearchReport};
use tauri::State;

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

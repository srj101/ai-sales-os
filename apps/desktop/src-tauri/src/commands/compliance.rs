use crate::state::AppState;
use domain::{ConsentRecord, EligibilityCheck, Suppression};
use tauri::State;

#[tauri::command]
pub async fn check_contact_eligibility(
    contact_id: String,
    campaign_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<EligibilityCheck, String> {
    state
        .services
        .check_contact_eligibility(&contact_id, campaign_id.as_deref())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn add_suppression(
    email: String,
    reason: String,
    state: State<'_, AppState>,
) -> Result<Suppression, String> {
    state
        .services
        .add_suppression(&email, &reason)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_suppressions(
    limit: Option<i64>,
    state: State<'_, AppState>,
) -> Result<Vec<Suppression>, String> {
    state
        .services
        .list_suppressions(limit.unwrap_or(100))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn record_consent(
    contact_id: Option<String>,
    email: String,
    jurisdiction: Option<String>,
    legal_basis: String,
    evidence: String,
    state: State<'_, AppState>,
) -> Result<ConsentRecord, String> {
    state
        .services
        .record_consent(contact_id, email, jurisdiction, legal_basis, evidence)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_sending_policy(state: State<'_, AppState>) -> Result<String, String> {
    Ok(state.services.get_sending_policy().await)
}

#[tauri::command]
pub async fn set_sending_policy(
    policy: String,
    state: State<'_, AppState>,
) -> Result<String, String> {
    state
        .services
        .set_sending_policy(&policy)
        .await
        .map_err(|e| e.to_string())
}

use crate::state::AppState;
use domain::{Asset, Deal, Task};
use tauri::State;

#[tauri::command]
pub async fn create_deal(
    company_id: String,
    contact_id: Option<String>,
    title: String,
    value_usd: Option<f64>,
    state: State<'_, AppState>,
) -> Result<Deal, String> {
    state
        .services
        .create_deal(company_id, contact_id, title, value_usd)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_deals(state: State<'_, AppState>) -> Result<Vec<Deal>, String> {
    state.services.list_deals().await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn update_deal_stage(
    id: String,
    stage: String,
    state: State<'_, AppState>,
) -> Result<Deal, String> {
    state
        .services
        .update_deal_stage(&id, &stage)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_tasks(state: State<'_, AppState>) -> Result<Vec<Task>, String> {
    state.services.list_tasks().await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn create_task(title: String, state: State<'_, AppState>) -> Result<Task, String> {
    state
        .services
        .create_task(title)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_assets(state: State<'_, AppState>) -> Result<Vec<Asset>, String> {
    state
        .services
        .assets
        .list_assets()
        .await
        .map_err(|e| e.to_string())
}

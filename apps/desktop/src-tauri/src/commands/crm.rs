use crate::state::AppState;
use domain::{Asset, Deal, Meeting, Note, Task};
use tauri::State;

#[tauri::command]
pub async fn complete_task(id: String, state: State<'_, AppState>) -> Result<(), String> {
    state
        .services
        .complete_task(&id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn add_note(
    entity_type: String,
    entity_id: String,
    content: String,
    state: State<'_, AppState>,
) -> Result<Note, String> {
    state
        .services
        .add_note(entity_type, entity_id, content)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_notes(
    entity_type: String,
    entity_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<Note>, String> {
    state
        .services
        .list_notes(&entity_type, &entity_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn register_video_asset(
    name: String,
    external_url: String,
    thumbnail_path: Option<String>,
    state: State<'_, AppState>,
) -> Result<Asset, String> {
    state
        .services
        .register_video_asset(name, external_url, thumbnail_path)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn import_asset_file(
    source_path: String,
    display_name: Option<String>,
    state: State<'_, AppState>,
) -> Result<Asset, String> {
    state
        .services
        .import_asset_file(&source_path, display_name)
        .await
        .map_err(|e| e.to_string())
}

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

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn schedule_meeting(
    title: String,
    scheduled_at: String,
    duration_minutes: i64,
    contact_id: Option<String>,
    deal_id: Option<String>,
    meeting_url: Option<String>,
    notes: Option<String>,
    state: State<'_, AppState>,
) -> Result<Meeting, String> {
    state
        .services
        .schedule_meeting(title, scheduled_at, duration_minutes, contact_id, deal_id, meeting_url, notes)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_meetings(state: State<'_, AppState>) -> Result<Vec<Meeting>, String> {
    state.services.list_meetings().await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn update_meeting_status(
    id: String,
    status: String,
    state: State<'_, AppState>,
) -> Result<Meeting, String> {
    state
        .services
        .update_meeting_status(&id, &status)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn delete_meeting(id: String, state: State<'_, AppState>) -> Result<(), String> {
    state
        .services
        .delete_meeting(&id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn export_meeting_ics(
    meeting_id: String,
    state: State<'_, AppState>,
) -> Result<(String, String), String> {
    state
        .services
        .export_meeting_ics(&meeting_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_booking_link(state: State<'_, AppState>) -> Result<Option<String>, String> {
    Ok(state.services.get_booking_link().await)
}

#[tauri::command]
pub async fn set_booking_link(url: String, state: State<'_, AppState>) -> Result<(), String> {
    state
        .services
        .set_booking_link(&url)
        .await
        .map_err(|e| e.to_string())
}

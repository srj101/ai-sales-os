use crate::state::AppState;
use domain::{Job, WorkerStatusSnapshot};
use tauri::State;

#[tauri::command]
pub async fn list_jobs(
    limit: Option<i64>,
    state: State<'_, AppState>,
) -> Result<Vec<Job>, String> {
    state
        .services
        .list_jobs(limit.unwrap_or(50))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn retry_job(id: String, state: State<'_, AppState>) -> Result<(), String> {
    state
        .services
        .retry_job(&id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn cancel_job(id: String, state: State<'_, AppState>) -> Result<(), String> {
    state
        .services
        .cancel_job(&id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_worker_status(
    state: State<'_, AppState>,
) -> Result<WorkerStatusSnapshot, String> {
    state
        .services
        .get_worker_status()
        .await
        .map_err(|e| e.to_string())
}

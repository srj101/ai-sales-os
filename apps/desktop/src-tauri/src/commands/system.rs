use crate::state::AppState;
use domain::SystemHealth;
use tauri::State;

#[tauri::command]
pub async fn pause_all(state: State<'_, AppState>) -> Result<(), String> {
    state.services.supervisor.pause_all();
    Ok(())
}

#[tauri::command]
pub async fn resume_all(state: State<'_, AppState>) -> Result<(), String> {
    state.services.supervisor.resume_all();
    Ok(())
}

#[tauri::command]
pub async fn pause_sending(state: State<'_, AppState>) -> Result<(), String> {
    state.services.supervisor.pause_sending();
    Ok(())
}

#[tauri::command]
pub async fn resume_sending(state: State<'_, AppState>) -> Result<(), String> {
    state.services.supervisor.resume_sending();
    Ok(())
}

#[tauri::command]
pub async fn get_system_health(state: State<'_, AppState>) -> Result<SystemHealth, String> {
    state
        .services
        .get_system_health()
        .await
        .map_err(|e| e.to_string())
}

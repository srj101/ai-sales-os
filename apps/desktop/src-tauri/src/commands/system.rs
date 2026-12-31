use crate::state::AppState;
use domain::{AiProviderConfig, SystemHealth};
use tauri::State;

#[tauri::command]
pub async fn list_ai_providers(state: State<'_, AppState>) -> Result<Vec<AiProviderConfig>, String> {
    state
        .services
        .list_ai_providers()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn save_ai_provider(
    id: Option<String>,
    name: String,
    provider_type: String,
    base_url: Option<String>,
    default_model: Option<String>,
    api_key: Option<String>,
    is_local: bool,
    enabled: bool,
    state: State<'_, AppState>,
) -> Result<AiProviderConfig, String> {
    state
        .services
        .save_ai_provider(id, name, provider_type, base_url, default_model, api_key, is_local, enabled)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn set_local_ai_enabled(
    enabled: bool,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state
        .services
        .set_local_ai_enabled(enabled)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn test_ai_provider(id: String, state: State<'_, AppState>) -> Result<String, String> {
    state
        .services
        .test_ai_provider(&id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn delete_ai_provider(id: String, state: State<'_, AppState>) -> Result<(), String> {
    state
        .services
        .delete_ai_provider(&id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_ollama_status(
    state: State<'_, AppState>,
) -> Result<application::OllamaStatus, String> {
    Ok(state.services.get_ollama_status().await)
}

#[tauri::command]
pub async fn start_ollama_now(
    state: State<'_, AppState>,
) -> Result<application::OllamaStatus, String> {
    state
        .services
        .start_ollama_now()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn stop_ollama_now(state: State<'_, AppState>) -> Result<application::OllamaStatus, String> {
    state.services.stop_managed_ollama().await;
    Ok(state.services.get_ollama_status().await)
}

#[tauri::command]
pub async fn save_discovery_api_key(
    source_type: String,
    name: String,
    api_key: String,
    state: State<'_, AppState>,
) -> Result<domain::DiscoverySource, String> {
    state
        .services
        .save_discovery_api_key(&source_type, &name, &api_key)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn save_google_cse_config(
    api_key: String,
    search_engine_id: String,
    state: State<'_, AppState>,
) -> Result<domain::DiscoverySource, String> {
    state
        .services
        .save_google_cse_config(&api_key, &search_engine_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_agency_profile(
    state: State<'_, AppState>,
) -> Result<Option<domain::AgencyProfile>, String> {
    state
        .services
        .get_agency_profile()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn save_agency_profile(
    name: String,
    website: Option<String>,
    description: Option<String>,
    positioning: Option<String>,
    state: State<'_, AppState>,
) -> Result<domain::AgencyProfile, String> {
    state
        .services
        .save_agency_profile(name, website, description, positioning)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn update_service(
    id: String,
    description: Option<String>,
    ideal_customer_profile: Option<String>,
    pricing_guidance: Option<String>,
    proof_points_json: Option<String>,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state
        .services
        .update_service(id, description, ideal_customer_profile, pricing_guidance, proof_points_json)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn open_external_url(url: String, state: State<'_, AppState>) -> Result<(), String> {
    state
        .services
        .open_external_url(&url)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn backup_database_now(state: State<'_, AppState>) -> Result<String, String> {
    state
        .services
        .backup_database_now()
        .await
        .map_err(|e| e.to_string())
}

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
pub async fn pause_discovery(state: State<'_, AppState>) -> Result<(), String> {
    state.services.supervisor.pause_discovery();
    Ok(())
}

#[tauri::command]
pub async fn resume_discovery(state: State<'_, AppState>) -> Result<(), String> {
    state.services.supervisor.resume_discovery();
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

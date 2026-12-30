use crate::state::AppState;
use application::{
    ClientEngagementRow, ContactExportResult, EngagementOverview, EspSyncConfig, EspSyncResult,
    PostgresSyncResult, PostgresSyncStatus, SendPulseEventsSyncResult, WebsiteSyncStatus,
};
use tauri::State;

#[tauri::command]
pub async fn export_contacts_csv(
    segment: String,
    format: String,
    include_suppressed: Option<bool>,
    state: State<'_, AppState>,
) -> Result<ContactExportResult, String> {
    state
        .services
        .export_contacts_csv(&segment, &format, include_suppressed.unwrap_or(false))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_esp_sync_config(state: State<'_, AppState>) -> Result<EspSyncConfig, String> {
    state
        .services
        .get_esp_sync_config()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn save_esp_sync_config(
    mailchimp_api_key: Option<String>,
    mailchimp_list_id: Option<String>,
    sendpulse_client_id: Option<String>,
    sendpulse_client_secret: Option<String>,
    sendpulse_book_id: Option<String>,
    webhook_url: Option<String>,
    webhook_token: Option<String>,
    state: State<'_, AppState>,
) -> Result<EspSyncConfig, String> {
    state
        .services
        .save_esp_sync_config(
            mailchimp_api_key,
            mailchimp_list_id,
            sendpulse_client_id,
            sendpulse_client_secret,
            sendpulse_book_id,
            webhook_url,
            webhook_token,
        )
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn sync_contacts_to_mailchimp(
    segment: String,
    tag: Option<String>,
    state: State<'_, AppState>,
) -> Result<EspSyncResult, String> {
    state
        .services
        .sync_contacts_to_mailchimp(&segment, tag)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn sync_contacts_to_sendpulse(
    segment: String,
    state: State<'_, AppState>,
) -> Result<EspSyncResult, String> {
    state
        .services
        .sync_contacts_to_sendpulse(&segment)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn sync_contacts_to_webhook(
    segment: String,
    state: State<'_, AppState>,
) -> Result<EspSyncResult, String> {
    state
        .services
        .sync_contacts_to_webhook(&segment)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_postgres_sync_status(
    state: State<'_, AppState>,
) -> Result<PostgresSyncStatus, String> {
    state
        .services
        .get_postgres_sync_status()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn save_postgres_sync_config(
    postgres_url: Option<String>,
    auto_sync_enabled: Option<bool>,
    state: State<'_, AppState>,
) -> Result<PostgresSyncStatus, String> {
    state
        .services
        .save_postgres_sync_config(postgres_url, auto_sync_enabled)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn sync_to_postgres_now(
    state: State<'_, AppState>,
) -> Result<PostgresSyncResult, String> {
    state
        .services
        .sync_to_postgres_now()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn restore_from_postgres_now(
    state: State<'_, AppState>,
) -> Result<PostgresSyncResult, String> {
    state
        .services
        .restore_from_postgres_now()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_website_sync_status(
    state: State<'_, AppState>,
) -> Result<WebsiteSyncStatus, String> {
    state
        .services
        .get_website_sync_status()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn sync_website_meetings_now(state: State<'_, AppState>) -> Result<u64, String> {
    state
        .services
        .sync_website_meetings_now()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn sync_sendpulse_events_now(
    state: State<'_, AppState>,
) -> Result<SendPulseEventsSyncResult, String> {
    state
        .services
        .sync_sendpulse_events_now()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_engagement_overview(
    state: State<'_, AppState>,
) -> Result<EngagementOverview, String> {
    state
        .services
        .get_engagement_overview()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_client_engagement(
    state_filter: String,
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> Result<Vec<ClientEngagementRow>, String> {
    state
        .services
        .list_client_engagement(&state_filter, limit.unwrap_or(200))
        .await
        .map_err(|e| e.to_string())
}

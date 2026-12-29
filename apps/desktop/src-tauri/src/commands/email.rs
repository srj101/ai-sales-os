use crate::state::AppState;
use domain::{
    Campaign, DnsCheck, DomainRecord, EmailAccount, EmailThread, InboundMessage, OutboundMessage,
};
use tauri::State;

#[tauri::command]
pub async fn list_email_accounts(state: State<'_, AppState>) -> Result<Vec<EmailAccount>, String> {
    state
        .services
        .list_email_accounts()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn connect_smtp(
    email_address: String,
    smtp_host: String,
    smtp_port: i64,
    imap_host: Option<String>,
    imap_port: Option<i64>,
    password: String,
    daily_limit: Option<i64>,
    state: State<'_, AppState>,
) -> Result<EmailAccount, String> {
    state
        .services
        .connect_smtp(
            email_address,
            smtp_host,
            smtp_port,
            imap_host,
            imap_port,
            password,
            daily_limit,
        )
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn add_domain(
    domain_name: String,
    state: State<'_, AppState>,
) -> Result<DomainRecord, String> {
    state
        .services
        .add_domain(&domain_name)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_domains(state: State<'_, AppState>) -> Result<Vec<DomainRecord>, String> {
    state
        .services
        .list_domains()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn check_domain_dns(
    domain_id: String,
    domain_name: String,
    selector: Option<String>,
    state: State<'_, AppState>,
) -> Result<Vec<DnsCheck>, String> {
    state
        .services
        .check_domain_dns(
            &domain_id,
            &domain_name,
            selector.as_deref().unwrap_or("default"),
        )
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn create_campaign(
    name: String,
    service_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<Campaign, String> {
    state
        .services
        .create_campaign(name, service_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_campaigns(state: State<'_, AppState>) -> Result<Vec<Campaign>, String> {
    state
        .services
        .list_campaigns()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn approve_campaign(id: String, state: State<'_, AppState>) -> Result<(), String> {
    state
        .services
        .approve_campaign(&id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn pause_campaign(id: String, state: State<'_, AppState>) -> Result<(), String> {
    state
        .services
        .pause_campaign(&id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn approve_email_draft(
    id: String,
    state: State<'_, AppState>,
) -> Result<OutboundMessage, String> {
    state
        .services
        .approve_email_draft(&id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_threads(
    limit: Option<i64>,
    state: State<'_, AppState>,
) -> Result<Vec<EmailThread>, String> {
    state
        .services
        .list_threads(limit.unwrap_or(50))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_thread_messages(
    thread_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<InboundMessage>, String> {
    state
        .services
        .get_thread_messages(&thread_id)
        .await
        .map_err(|e| e.to_string())
}

use crate::state::AppState;
use domain::{
    Campaign, DnsCheck, DomainRecord, EmailAccount, EmailTemplate, EmailThread, InboundMessage,
    OutboundMessage, Sequence, SequenceEnrollment, SequenceStep,
};
use email_engine::{ContentCheckResult, PkceChallenge};
use std::collections::HashMap;
use tauri::State;

#[tauri::command]
pub async fn connect_sendpulse_api(
    email_address: String,
    api_key: String,
    from_name: Option<String>,
    daily_limit: Option<i64>,
    state: State<'_, AppState>,
) -> Result<EmailAccount, String> {
    state
        .services
        .connect_sendpulse_api(email_address, api_key, from_name, daily_limit)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn connect_gmail_browser(
    client_id: String,
    client_secret: Option<String>,
    login_hint: Option<String>,
    state: State<'_, AppState>,
) -> Result<EmailAccount, String> {
    state
        .services
        .connect_gmail_browser(client_id, client_secret, login_hint)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn start_gmail_oauth(
    client_id: String,
    redirect_uri: String,
    login_hint: Option<String>,
    state: State<'_, AppState>,
) -> Result<PkceChallenge, String> {
    state
        .services
        .start_gmail_oauth(&client_id, &redirect_uri, login_hint.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn finish_gmail_oauth(
    email_address: String,
    client_id: String,
    client_secret: Option<String>,
    code: String,
    verifier: String,
    redirect_uri: String,
    state: State<'_, AppState>,
) -> Result<EmailAccount, String> {
    state
        .services
        .finish_gmail_oauth(email_address, client_id, client_secret, code, verifier, redirect_uri)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn test_email_account(
    account_id: String,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    state
        .services
        .test_email_account(&account_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn disconnect_account(
    account_id: String,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state
        .services
        .disconnect_account(&account_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_domain_health(
    domain_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<DnsCheck>, String> {
    state
        .services
        .get_domain_health(&domain_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn create_template(
    name: String,
    subject: String,
    text_body: String,
    html_body: Option<String>,
    state: State<'_, AppState>,
) -> Result<EmailTemplate, String> {
    state
        .services
        .create_template(name, subject, text_body, html_body)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_templates(state: State<'_, AppState>) -> Result<Vec<EmailTemplate>, String> {
    state
        .services
        .list_templates()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn create_email_draft(
    campaign_id: Option<String>,
    contact_id: String,
    account_id: String,
    subject: String,
    text_body: String,
    html_body: Option<String>,
    state: State<'_, AppState>,
) -> Result<OutboundMessage, String> {
    state
        .services
        .create_email_draft(campaign_id, contact_id, account_id, subject, text_body, html_body)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn update_email_draft(
    id: String,
    subject: String,
    text_body: String,
    html_body: Option<String>,
    state: State<'_, AppState>,
) -> Result<OutboundMessage, String> {
    state
        .services
        .update_email_draft(&id, subject, text_body, html_body)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_outbound_messages(
    limit: Option<i64>,
    state: State<'_, AppState>,
) -> Result<Vec<OutboundMessage>, String> {
    state
        .services
        .list_outbound_messages(limit.unwrap_or(50))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn queue_approved_message(
    message_id: String,
    state: State<'_, AppState>,
) -> Result<String, String> {
    state
        .services
        .queue_approved_message(&message_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn reconcile_send(
    message_id: String,
    confirmed_sent: bool,
    provider_message_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state
        .services
        .reconcile_send(&message_id, confirmed_sent, provider_message_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn check_draft_content(
    subject: String,
    text_body: String,
    html_body: Option<String>,
    state: State<'_, AppState>,
) -> Result<ContentCheckResult, String> {
    Ok(state
        .services
        .check_draft_content(&subject, &text_body, html_body.as_deref()))
}

#[tauri::command]
pub async fn preview_merge_fields(
    template: String,
    vars: HashMap<String, String>,
    state: State<'_, AppState>,
) -> Result<String, String> {
    Ok(state.services.preview_merge_fields(&template, &vars))
}

#[tauri::command]
pub async fn generate_video_card_html(
    title: String,
    video_url: String,
    thumbnail_url: String,
    state: State<'_, AppState>,
) -> Result<String, String> {
    Ok(state
        .services
        .generate_video_card_html(&title, &video_url, &thumbnail_url))
}

#[tauri::command]
pub async fn create_sequence(
    campaign_id: String,
    name: String,
    state: State<'_, AppState>,
) -> Result<Sequence, String> {
    state
        .services
        .create_sequence(&campaign_id, &name)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_sequences(
    campaign_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<Vec<Sequence>, String> {
    state
        .services
        .list_sequences(campaign_id.as_deref())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn add_sequence_step(
    sequence_id: String,
    step_order: i64,
    action_type: String,
    delay_seconds: i64,
    configuration_json: Option<String>,
    state: State<'_, AppState>,
) -> Result<SequenceStep, String> {
    state
        .services
        .add_sequence_step(&sequence_id, step_order, &action_type, delay_seconds, configuration_json)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_sequence_steps(
    sequence_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<SequenceStep>, String> {
    state
        .services
        .list_sequence_steps(&sequence_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn enroll_contact(
    sequence_id: String,
    contact_id: String,
    state: State<'_, AppState>,
) -> Result<SequenceEnrollment, String> {
    state
        .services
        .enroll_contact(&sequence_id, &contact_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn set_sequence_active(
    sequence_id: String,
    active: bool,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state
        .services
        .set_sequence_active(&sequence_id, active)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn sync_inbox(
    account_id: String,
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> Result<usize, String> {
    state
        .services
        .sync_inbox_account(&account_id, limit.unwrap_or(20))
        .await
        .map_err(|e| e.to_string())
}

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

#[tauri::command]
pub async fn generate_email_draft(
    contact_id: String,
    state: State<'_, AppState>,
) -> Result<application::GeneratedEmailDraft, String> {
    state
        .services
        .generate_email_draft(&contact_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn generate_reply_draft(
    inbound_subject: String,
    inbound_body: String,
    classification: String,
    state: State<'_, AppState>,
) -> Result<application::GeneratedEmailDraft, String> {
    state
        .services
        .generate_reply_draft(&inbound_subject, &inbound_body, &classification)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn send_test_email(
    account_id: String,
    to_email: String,
    subject: String,
    text_body: String,
    html_body: Option<String>,
    state: State<'_, AppState>,
) -> Result<domain::SendResult, String> {
    state
        .services
        .send_test_email(&account_id, &to_email, &subject, &text_body, html_body)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn delete_sequence_step(
    step_id: String,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state
        .services
        .delete_sequence_step(&step_id)
        .await
        .map_err(|e| e.to_string())
}

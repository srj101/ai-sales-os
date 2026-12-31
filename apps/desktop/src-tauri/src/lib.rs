mod commands;
mod events;
mod setup;
mod state;

use state::AppState;
use tauri::RunEvent;

pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,ai_sales_os=debug".into()),
        )
        .init();

    let app_state = tauri::async_runtime::block_on(setup::init_services())
        .expect("AI Sales OS failed to initialize local runtime");
    let shutdown_services = app_state.services.clone();

    let app = tauri::Builder::default()
        .manage::<AppState>(app_state)
        .setup(|app| {
            setup::attach_event_bridge(app);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // Dashboard & Analytics
            commands::dashboard::get_dashboard_summary,
            commands::dashboard::get_activity_feed,
            commands::dashboard::list_services,
            commands::dashboard::get_campaign_metrics,
            commands::dashboard::get_pipeline_metrics,
            // Companies, Discovery, Research, Opportunities, Contacts
            commands::companies::import_companies_csv,
            commands::companies::import_companies_xlsx,
            commands::companies::list_discovery_runs,
            commands::companies::list_discovery_sources,
            commands::companies::save_discovery_source,
            commands::companies::toggle_discovery_source,
            commands::companies::delete_discovery_source,
            commands::companies::run_discovery_now,
            commands::companies::get_discovery_interval_secs,
            commands::companies::set_discovery_interval_secs,
            commands::companies::get_discovery_market_status,
            commands::companies::set_discovery_regions,
            commands::companies::list_companies,
            commands::companies::get_company,
            commands::companies::search_companies,
            commands::companies::merge_companies,
            commands::companies::start_company_research,
            commands::companies::get_research_report,
            commands::companies::list_research_evidence,
            commands::companies::list_opportunities,
            commands::companies::approve_opportunity,
            commands::companies::add_contact,
            commands::companies::discover_contacts_from_website,
            commands::companies::list_contacts,
            commands::companies::list_curated_leads,
            commands::companies::verify_contact_email,
            // Compliance
            commands::compliance::check_contact_eligibility,
            commands::compliance::add_suppression,
            commands::compliance::list_suppressions,
            commands::compliance::record_consent,
            commands::compliance::get_sending_policy,
            commands::compliance::set_sending_policy,
            // Email, Domains, Campaigns, Composer, Sequences, Inbox
            commands::email::list_email_accounts,
            commands::email::connect_smtp,
            commands::email::connect_sendpulse_api,
            commands::email::connect_gmail_browser,
            commands::email::start_gmail_oauth,
            commands::email::finish_gmail_oauth,
            commands::email::test_email_account,
            commands::email::disconnect_account,
            commands::email::add_domain,
            commands::email::list_domains,
            commands::email::check_domain_dns,
            commands::email::get_domain_health,
            commands::email::create_campaign,
            commands::email::list_campaigns,
            commands::email::approve_campaign,
            commands::email::pause_campaign,
            commands::email::create_template,
            commands::email::list_templates,
            commands::email::create_email_draft,
            commands::email::update_email_draft,
            commands::email::list_outbound_messages,
            commands::email::approve_email_draft,
            commands::email::queue_approved_message,
            commands::email::reconcile_send,
            commands::email::check_draft_content,
            commands::email::preview_merge_fields,
            commands::email::generate_video_card_html,
            commands::email::create_sequence,
            commands::email::list_sequences,
            commands::email::add_sequence_step,
            commands::email::list_sequence_steps,
            commands::email::enroll_contact,
            commands::email::set_sequence_active,
            commands::email::sync_inbox,
            commands::email::list_threads,
            commands::email::get_thread_messages,
            commands::email::generate_email_draft,
            commands::email::generate_reply_draft,
            commands::email::send_test_email,
            commands::email::delete_sequence_step,
            // CRM & Assets
            commands::crm::create_deal,
            commands::crm::list_deals,
            commands::crm::update_deal_stage,
            commands::crm::list_tasks,
            commands::crm::create_task,
            commands::crm::complete_task,
            commands::crm::add_note,
            commands::crm::list_notes,
            commands::crm::list_assets,
            commands::crm::register_video_asset,
            commands::crm::import_asset_file,
            commands::crm::schedule_meeting,
            commands::crm::list_meetings,
            commands::crm::update_meeting_status,
            commands::crm::delete_meeting,
            commands::crm::export_meeting_ics,
            commands::crm::get_booking_link,
            commands::crm::set_booking_link,
            // Jobs
            commands::jobs::list_jobs,
            commands::jobs::retry_job,
            commands::jobs::cancel_job,
            commands::jobs::get_worker_status,
            // System Controls, AI Providers & Backup
            commands::system::pause_all,
            commands::system::resume_all,
            commands::system::pause_sending,
            commands::system::resume_sending,
            commands::system::pause_discovery,
            commands::system::resume_discovery,
            commands::system::get_system_health,
            commands::system::list_ai_providers,
            commands::system::save_ai_provider,
            commands::system::test_ai_provider,
            commands::system::delete_ai_provider,
            commands::system::set_local_ai_enabled,
            commands::system::get_ollama_status,
            commands::system::start_ollama_now,
            commands::system::stop_ollama_now,
            commands::system::save_discovery_api_key,
            commands::system::save_google_cse_config,
            commands::system::get_agency_profile,
            commands::system::save_agency_profile,
            commands::system::update_service,
            commands::system::open_external_url,
            commands::system::backup_database_now,
            // Export & External ESP Sync
            commands::export::export_contacts_csv,
            commands::export::get_esp_sync_config,
            commands::export::save_esp_sync_config,
            commands::export::sync_contacts_to_mailchimp,
            commands::export::sync_contacts_to_sendpulse,
            commands::export::sync_contacts_to_webhook,
            commands::export::get_postgres_sync_status,
            commands::export::save_postgres_sync_config,
            commands::export::sync_to_postgres_now,
            commands::export::restore_from_postgres_now,
            commands::export::get_website_sync_status,
            commands::export::sync_website_meetings_now,
            commands::export::sync_sendpulse_events_now,
            commands::export::get_engagement_overview,
            commands::export::list_client_engagement,
            commands::export::get_autopilot_status,
            commands::export::save_autopilot_config,
            commands::export::preview_autopilot_candidates,
            commands::export::run_autopilot_cycle_now,
            commands::export::sync_inbound_replies_now,
            commands::export::send_thread_reply,
            commands::export::get_google_oauth_config,
            commands::export::save_google_oauth_config,
            commands::export::get_google_calendar_status,
            commands::export::connect_google_calendar_browser,
            commands::export::confirm_meeting_with_google_meet,
            commands::export::disconnect_google_calendar,
        ])
        .build(tauri::generate_context!())
        .expect("error building AI Sales OS Tauri app");

    app.run(move |_handle, event| {
        if let RunEvent::ExitRequested { .. } | RunEvent::Exit = event {
            let svc = shutdown_services.clone();
            tauri::async_runtime::block_on(async move {
                svc.shutdown().await;
            });
        }
    });
}

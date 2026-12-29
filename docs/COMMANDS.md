# AI Sales OS — Tauri Command & Event Contracts

All frontend-to-backend communication uses typed Tauri commands and events. No local REST server is exposed.

## Commands

| Domain | Commands |
| --- | --- |
| Dashboard | `get_dashboard_summary`, `get_activity_feed` |
| Discovery | `create_discovery_run`, `pause_discovery`, `get_discovery_runs`, `import_companies_csv` |
| Companies | `list_companies`, `get_company`, `update_company`, `merge_companies`, `search_companies` |
| Research | `start_company_research`, `get_research_report`, `refresh_research` |
| Opportunities | `list_opportunities`, `score_opportunity`, `approve_opportunity` |
| Contacts | `discover_contacts`, `verify_contact_email`, `list_contacts` |
| Compliance | `check_contact_eligibility`, `add_suppression`, `list_suppressions`, `record_consent` |
| Email Accounts | `connect_gmail`, `connect_smtp`, `list_email_accounts`, `test_email_account`, `disconnect_account` |
| Domains | `add_domain`, `list_domains`, `check_domain_dns`, `get_domain_health` |
| Campaigns | `create_campaign`, `list_campaigns`, `update_campaign`, `approve_campaign`, `pause_campaign` |
| Templates & Drafts | `create_template`, `generate_email_draft`, `update_email_draft`, `approve_email_draft` |
| Sequences | `create_sequence`, `update_sequence`, `enroll_contact`, `pause_sequence` |
| Sending | `queue_approved_message`, `cancel_message`, `get_send_status`, `reconcile_send` |
| Inbox | `sync_inbox`, `list_threads`, `get_thread`, `classify_reply`, `draft_reply` |
| CRM | `create_deal`, `list_deals`, `update_deal_stage`, `create_task`, `list_tasks`, `add_note` |
| Assets | `import_asset`, `list_assets`, `attach_asset_to_message` |
| Jobs | `list_jobs`, `retry_job`, `cancel_job`, `get_worker_status` |
| Analytics | `get_campaign_metrics`, `get_pipeline_metrics` |
| AI | `get_ai_providers`, `test_ai_provider`, `update_ai_settings` |
| System | `pause_all`, `resume_all`, `pause_sending`, `resume_sending`, `get_system_health`, `get_app_status` |

## Events

```text
job:created              job:started             job:progress
job:completed            job:failed              discovery:company_found
research:progress        research:completed      email:approved
email:sent               email:bounced           email:reply_received
campaign:status_changed  inbox:message_received  system:health_changed
system:paused            system:resumed
```

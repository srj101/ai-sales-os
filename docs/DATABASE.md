# AI Sales OS — Database Schema & Configuration

## SQLite Runtime Pragmas

```sql
PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;
PRAGMA foreign_keys = ON;
PRAGMA busy_timeout = 5000;
PRAGMA temp_store = MEMORY;
PRAGMA cache_size = -32000;
PRAGMA mmap_size = 268435456;
```

## Migrations

- `migrations/0001_initial_schema.sql` — Agency & services, discovery, companies (with unique normalized domain index), research & evidence, opportunities & evidence links, contacts & verifications, compliance (consent, suppressions, eligibility), email accounts & domains & DNS checks, campaigns & targets & templates, sequences & steps & enrollments, outbound messages & send attempts & events, inbox threads & inbound messages & attachments, jobs & job attempts, audit logs.
- `migrations/0002_crm_assets_ai_analytics.sql` — CRM (`deals`, `tasks`, `notes`, `meetings`), assets (`asset_categories`, `assets`, `asset_usage`), AI (`ai_provider_configs`, `prompt_versions`, `ai_runs`), approvals (`approval_requests`, `approval_events`), automation (`automation_rules`), analytics (`campaign_metrics`, `sales_metrics`), and `app_settings`.
- `migrations/0003_fts5_search.sql` — SQLite FTS5 virtual tables and sync triggers for `companies`, `contacts`, `research_reports`, and `inbound_messages`.

## Key Invariants

- `companies.primary_domain` has a partial `UNIQUE` index where non-null to guarantee canonical deduplication.
- `suppressions.email_normalized` is `UNIQUE` and lowercased/trimmed.
- `campaign_targets` enforces `UNIQUE(campaign_id, contact_id)`.
- `sequence_enrollments` enforces `UNIQUE(sequence_id, contact_id)`.
- `send_attempts` enforces `UNIQUE(message_id, attempt_number)`.
- `jobs.idempotency_key` is `UNIQUE` to prevent duplicate job execution.
- Secrets (`password`, `oauth_refresh_token`, `api_key`) are **never** stored in SQLite; only `keychain_reference` strings.

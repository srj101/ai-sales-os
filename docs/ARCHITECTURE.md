# AI Sales OS — Architecture & Crate Dependency Graph

## Layered Dependency Direction

```text
                Desktop UI (React + TypeScript + Vite)
                                │
                    Tauri 2 Commands & Events
                                │
                         application crate
                                │
        ┌───────────────────────┼───────────────────────┐
        ▼                       ▼                       ▼
   job_engine             infrastructure          feature crates
        │                       │                (discovery, crawler,
        │                       │                 company_intel, opp,
        │                       │                 contacts, verify,
        │                       │                 ai, email, campaign,
        │                       │                 sequence, inbox, crm,
        │                       │                 domain_health, assets,
        │                       │                 compliance, analytics)
        └───────────────────────┼───────────────────────┘
                                ▼
                    database / security / notifications
                                │
                                ▼
                          domain crate
                    (zero internal deps)
```

## Complete 23-Crate Graph

| Crate | Tier | Internal Dependencies | Responsibility |
| --- | --- | --- | --- |
| `domain` | 0 | none | Core entities, IDs, enums, state machines, traits, errors, hashing, normalization |
| `security` | 1 | `domain` | `SecretStore` (macOS Keychain + in-memory), SSRF validator, attachment policy, secret redaction, HTML sanitizer |
| `database` | 1 | `domain` | SQLite WAL pool, migrations, repositories, FTS5 search, backup helpers |
| `notifications` | 1 | `domain` | Typed event bus (`tokio::sync::broadcast`) + macOS notification trait |
| `job_engine` | 2 | `domain`, `database`, `notifications` | Supervisor, worker pools, leases, retries with jitter, recovery, cancellation, shutdown |
| `compliance` | 2 | `domain`, `database` | Jurisdiction rules (`CAN-SPAM`, `UK PECR`, `CASL`, `AU Spam Act`), consent, suppression, pre-send guard |
| `discovery` | 2 | `domain`, `database`, `security` | Source adapters, CSV import, Google Places API adapter, normalization & deduplication |
| `crawler` | 2 | `domain`, `security` | SSRF-safe Reqwest HTTP fetcher, `scraper` HTML extraction, redirect/size/timeout guards |
| `ai_engine` | 2 | `domain`, `security` | `LlmProvider` adapters (Cloud OpenAI-compat, Anthropic, optional Ollama), prompts, evidence validator |
| `company_intelligence` | 2 | `domain`, `database`, `crawler`, `ai_engine` | Company research orchestration, structured report & evidence persistence |
| `opportunity_engine` | 2 | `domain`, `database`, `ai_engine` | Service fit scoring, fact vs. hypothesis enforcement, opportunity evidence linking |
| `contact_intelligence` | 2 | `domain`, `database`, `crawler` | Decision-maker discovery, seniority scoring, source attribution |
| `email_verification` | 2 | `domain`, `database` | Syntax, disposable domain check, MX lookup via Hickory DNS, verification persistence |
| `domain_health` | 2 | `domain`, `database` | MX, SPF, DKIM, DMARC evaluation via Hickory DNS, readiness status calculation |
| `email_engine` | 2 | `domain`, `database`, `security`, `compliance` | Lettre SMTP adapter, Gmail API OAuth adapter, approval hash guard, send attempts, reconciliation |
| `campaign_engine` | 2 | `domain`, `database`, `compliance`, `email_engine` | Campaigns, targets, draft approval locking, campaign lifecycle |
| `sequence_engine` | 2 | `domain`, `database`, `compliance`, `email_engine`, `job_engine` | Multi-step sequences, enrollments, conditional follow-ups, reply/bounce/opt-out stops |
| `inbox_engine` | 2 | `domain`, `database`, `security`, `ai_engine`, `sequence_engine` | IMAP/Gmail sync adapters, threading, AI reply classification, auto-stop hook |
| `crm` | 2 | `domain`, `database` | Deals, validated pipeline stage transitions, tasks, notes, meetings |
| `asset_manager` | 2 | `domain`, `database`, `security` | Local media/document import, size/type enforcement, video thumbnail metadata, usage tracking |
| `analytics` | 2 | `domain`, `database` | Dashboard summary, activity feed, campaign & pipeline metrics |
| `infrastructure` | 3 | `domain`, `security`, `database`, `discovery`, `crawler`, `ai_engine`, `email_engine`, `inbox_engine`, `domain_health` | App data paths (`~/Library/Application Support/AISalesOS/`), config loader, adapter factory |
| `application` | 3 | all crates | `AppServices` facade, lifecycle boot/pause/resume/shutdown, Tauri-ready use cases |

## Worker Lifecycle (App-Open Only)

1. App launches -> loads `AppPaths` -> opens SQLite WAL pool -> runs migrations.
2. `JobSupervisor::start()` recovers any `running` / expired-lease jobs back to `queued` (or `reconciliation_required` for ambiguous email sends).
3. Bounded Tokio worker loops run under `Semaphore` concurrency limits tuned for responsive local desktop execution.
4. User closes app -> `CancellationToken` cancels new work -> in-flight safe ops finish within shutdown window -> running jobs transition to `paused` and leases clear -> SQLite checkpoints & closes cleanly.
5. No LaunchAgent or background process persists after exit.

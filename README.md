# AI Sales OS

**Local-first, Rust-powered desktop sales automation platform engineered for Apple Silicon (16 GB Mac mini M-series Pro).**

No VPS. No always-running daemon. No LaunchAgent. No Redis. Background workers run **only while the desktop app is open** — quitting pauses work safely in SQLite WAL, and reopening recovers unfinished jobs automatically.

![Tauri 2](https://img.shields.io/badge/Tauri-2.x-24C8DB?logo=tauri&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-24--crate%20workspace-000000?logo=rust&logoColor=white)
![React](https://img.shields.io/badge/React-18%20%2B%20TypeScript-61DAFB?logo=react&logoColor=14171A)
![SQLite](https://img.shields.io/badge/SQLite-WAL%20%2B%20FTS5-003B57?logo=sqlite&logoColor=white)
![Platform](https://img.shields.io/badge/macOS-Apple%20Silicon-14171A?logo=apple&logoColor=white)

---

## Why This Exists

Most outbound sales tools are either fragile scripts glued to an email sender or cloud SaaS platforms holding your credentials and prospect data. **AI Sales OS** is built as a disciplined, single-binary macOS desktop application with strict engineering guardrails:

- **App-open-only execution:** Tokio supervisor recovers durable SQLite jobs on launch and transitions active jobs to `paused` on exit.
- **Compliance-first outreach:** Verifying an email address never grants permission to send. Every recipient passes a separate jurisdiction-aware check (`CAN-SPAM`, `UK PECR/GDPR`, `CASL`, `Australia Spam Act`) and global suppression overrides.
- **Approval-locked sending:** Drafts carry a SHA-256 `approved_version_hash`. Any edit invalidates approval; ambiguous SMTP/API timeouts enter `reconciliation_required` instead of blind retries.
- **Evidence-first intelligence:** Opportunities separate verified public-source observations from AI hypotheses, downgrading unverified or invalid-URL claims for human review.
- **Keychain-backed secrets:** SMTP/IMAP passwords, Gmail OAuth 2 PKCE tokens, and AI API keys reside in **macOS Keychain** behind a `SecretStore` trait — never stored in SQLite or logs.
- **SSRF & content hardening:** Crawler validates every redirect hop against private/loopback/CGNAT/metadata IPs; attachments enforce allowlists and size caps; HTML email previews strip unsafe tags and handlers.

---

## Architecture

24-member Cargo workspace (23 domain-isolated crates + `apps/desktop/src-tauri`) with a strict acyclic dependency graph:

```text
                Desktop UI (React + TypeScript + Vite + Tailwind)
                                        │
                            Tauri 2 Commands & Events
                                        │
                                   application
                                        │
        ┌───────────────────────────────┼───────────────────────────────┐
        ▼                               ▼                               ▼
   job_engine                    infrastructure                   feature crates
 (Tokio supervisor,          (macOS paths, RAM monitor,       (discovery, crawler,
  leases, retries,            config & adapter wiring)         company_intelligence,
  pause & recovery)                                            opportunity_engine,
                                                               contact_intelligence,
                                                               email_verification,
                                                               domain_health, ai_engine,
                                                               email_engine, campaign_engine,
                                                               sequence_engine, inbox_engine,
                                                               crm, asset_manager, analytics,
                                                               compliance)
        └───────────────────────────────┼───────────────────────────────┘
                                        ▼
                         database / security / notifications
                                        │
                                        ▼
                                     domain
                             (zero internal deps)
```

---

## Desktop Workbench (13 Interactive Views)

| Area | Capabilities |
| --- | --- |
| **Overview** | 12 live KPIs, macOS unified RAM & pressure indicator, worker concurrency panel, audit feed, durable job queue with retry/cancel |
| **Lead Discovery** | CSV import with canonical domain/name deduplication and persisted discovery run history |
| **Companies** | SQLite FTS5 search, company inspector, research report & evidence list, public email scanner |
| **Opportunities** | Verified observation vs. AI hypothesis scoring and human approval workflow |
| **Contacts** | Decision-maker management (word-boundary seniority scoring), Hickory DNS MX/syntax verification, separate legal eligibility checks, suppression list |
| **Campaigns & Composer** | Campaign/sequence builder, templates, HTML/plain-text studio, `{{merge_fields}}`, spam/opt-out checker, clickable YouTube/Loom thumbnail card generator, desktop/mobile preview, approval hash lock, send queueing & reconciliation |
| **Unified Inbox** | Pure-Rust TLS IMAP sync (`tokio-rustls` + `aws-lc-rs`), thread view, reply classification, auto-stop sequences on reply, auto-suppress unsubscribes & bounces |
| **Sales Pipeline (CRM)** | 11-stage Kanban board (`new_lead` → `won`/`lost`) with validated stage transitions, tasks checklist, notes |
| **Email Accounts** | SMTP/IMAP setup (Keychain secrets), Gmail OAuth 2.0 S256 PKCE + REST API sender, connection test & disconnect |
| **Domains** | Live MX, SPF, DKIM selector, and DMARC checks with pass/warn/fail diagnostics |
| **Asset Library** | File attachment validation (SHA-256 + MIME/size guards) and hosted video link assets |
| **Analytics** | Campaign performance and pipeline value breakdown by stage |
| **Settings & AI** | Local runtime health, optional Ollama toggle (auto-throttled under memory pressure), cloud AI provider config (Keychain keys), 6 service categories, one-click SQLite backup |

Persistent **Pause sending** and **Emergency stop** controls remain pinned in the top bar across every screen.

---

## 16 GB Apple Silicon Tuning

| Subsystem | Default Concurrency | Memory Budget Target |
| --- | --- | --- |
| macOS & system services | — | 3–4 GB |
| Tauri + React UI | — | 300–700 MB |
| Rust core & Tokio workers | Crawl `4`, Research `3`, Discovery `2`, Contacts `2`, Verify `2`, AI `2`, Inbox `2`, Send `1`, Browser `1` | 300–700 MB |
| SQLite (WAL + FTS5) | Single controlled writer path | 100–300 MB |
| Playwright sidecar *(optional)* | `1` (SSRF-checked) | 500 MB–1.5 GB |
| Local AI via Ollama *(optional, off by default)* | Auto-throttled on pressure | 2–5 GB |
| Safety margin | — | 2–3 GB |

---

## Tech Stack

| Layer | Technology |
| --- | --- |
| Desktop shell | Tauri 2 (`AI Sales OS.app`) |
| Backend | Rust (2021 edition), Tokio, `async-trait`, Serde, `tracing` |
| Frontend | React 18, TypeScript, Vite 6, Tailwind CSS, Lucide |
| Database | SQLite (WAL, foreign keys, SQLx migrations, FTS5 full-text search) |
| Email & Inbox | `lettre` (SMTP/TLS), Gmail OAuth 2 PKCE + REST API, `tokio-rustls` IMAP |
| Discovery & DNS | Reqwest (`rustls-tls`), `scraper`, CSV, Hickory DNS, optional Playwright |
| Security | macOS Keychain (`keyring`), SSRF IP/redirect guard, HTML sanitizer, secret redactor |

---

## Local Data Layout

```text
~/Library/Application Support/AISalesOS/
├── database/
│   ├── sales-os.sqlite
│   └── backups/
├── assets/
│   ├── attachments/  images/  videos/  thumbnails/  documents/  demos/
├── research/
├── exports/
├── logs/
├── cache/
└── config/
```

---

## Quick Start

```bash
# Run full workspace tests and frontend build
./scripts/check.sh

# Strict Rust lint check
cargo clippy --workspace --all-targets -- -D warnings

# Launch desktop app in dev mode
cd apps/desktop && pnpm install && pnpm tauri dev

# Build macOS .app bundle (debug)
cd apps/desktop && pnpm tauri build --debug --bundles app

# Create a timestamped SQLite WAL backup
./scripts/backup.sh
```

> **Credentials:** Live Gmail OAuth, SMTP/IMAP sending, Google Places discovery, and cloud LLM calls require your own credentials entered inside the app. They are stored in macOS Keychain and never committed to git or written to SQLite.

---

## Engineering Documentation

- [Technical SRS](docs/SRS.md)
- [Architecture & Crate Dependency Graph](docs/ARCHITECTURE.md)
- [Database Schema & Invariants](docs/DATABASE.md)
- [Tauri Command & Event Contracts](docs/COMMANDS.md)
- [Security & Reliability Controls](docs/SECURITY.md)
- [Implementation Roadmap](docs/IMPLEMENTATION.md)
- [Ticket Tracker (`ASOS-001`–`ASOS-028`)](docs/TICKETS.md)

## Status

All foundation and full-completion tickets (`ASOS-001`–`ASOS-028`) are complete, with `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (unit tests + 7 E2E SRS acceptance tests), `pnpm build`, and native macOS `AI Sales OS.app` bundling all passing.

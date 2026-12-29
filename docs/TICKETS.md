# AI Sales OS — Engineering Ticket Tracker

Status legend: `[ ]` todo · `[~]` in progress · `[x]` done · `[!]` blocked

| ID | Phase | Title | Acceptance Criteria | Status | Verification |
| --- | --- | --- | --- | --- | --- |
| ASOS-001 | P1 | Initialize private repo & architecture docs | Repo `srj101/ai-sales-os` private, SRS/Arch/DB/Commands/Security/Implementation docs & tracker committed | `[x]` | `gh repo view srj101/ai-sales-os` (`e39deca`) |
| ASOS-002 | P1 | Scaffold 23-crate Cargo workspace & manifests | All 23 crates + `apps/desktop/src-tauri` declared in workspace, acyclic dependency graph | `[x]` | `cargo clippy --workspace --all-targets -- -D warnings` |
| ASOS-003 | P1 | Typed Rust `domain` crate | All entities, enums, state machines, traits, approval hash, company normalization, unit tests | `[x]` | `cargo test -p domain` |
| ASOS-004 | P1 | SQLite schema migrations (0001, 0002, 0003 FTS5) | All core + CRM + assets + AI + approvals + analytics + FTS5 tables migrate cleanly with WAL & FKs | `[x]` | `cargo test -p application --test srs_acceptance` |
| ASOS-005 | P1 | `database` pool, pragmas, repositories & FTS5 search | Single-writer friendly pool, CRUD repos for companies/contacts/jobs/campaigns/compliance/CRM/analytics | `[x]` | `cargo test --workspace` |
| ASOS-006 | P1 | `security` crate (Keychain, SSRF, attachments, redact, HTML) | Blocks private/metadata URLs, enforces file limits, redacts secrets, Keychain + in-memory test store | `[x]` | `cargo test -p security` (6/6 pass) |
| ASOS-007 | P1 | `notifications` event bus | Typed `AppEvent` enum matching Tauri event names, broadcast channel, macOS notifier trait | `[x]` | `cargo test -p notifications` (1/1 pass) |
| ASOS-008 | P1 | `job_engine` Tokio supervisor & durable queue | Idempotency, priority, retries + jitter, leases, crash recovery, shutdown -> PAUSED, global/send pause | `[x]` | `cargo test -p job_engine` + `srs_05` |
| ASOS-009 | P2 | `discovery` & `crawler` crates | Canonical dedup, CSV import, source adapter trait, SSRF-safe HTTP fetcher + `scraper` extractor | `[x]` | `cargo test -p crawler` + `srs_01` |
| ASOS-010 | P3 | `ai_engine`, `company_intelligence`, `opportunity_engine` | Provider trait (OpenAI-compat/Ollama), evidence validation (fact vs hypothesis), scoring | `[x]` | `cargo test -p ai_engine` (2/2) + `srs_05` |
| ASOS-011 | P3 | `contact_intelligence` & `email_verification` | Decision-maker role scoring (word-boundary safe), syntax/disposable/MX verification records | `[x]` | `cargo test -p contact_intelligence -p email_verification` |
| ASOS-012 | P4 | `compliance` & `domain_health` crates | CAN-SPAM/UK PECR/CASL/AU Spam Act rules, suppression override, SPF/DKIM/DMARC/MX evaluation | `[x]` | `cargo test -p domain_health` + `srs_02` |
| ASOS-013 | P4/P5 | `email_engine`, `campaign_engine`, `sequence_engine` | Approval hash lock, invalidation on edit, pre-send guard, ambiguous send reconciliation, reply/bounce stop | `[x]` | `srs_03` + `srs_04` |
| ASOS-014 | P6 | `inbox_engine`, `crm`, `asset_manager`, `analytics` | Reply classification + auto-stop hook, deal stage transitions, asset limits, dashboard/pipeline metrics | `[x]` | `srs_04` + `cargo test --workspace` |
| ASOS-015 | P1 | `infrastructure` & `application` orchestration | `AppPaths`, config loader, `AppServices` facade, lifecycle start/pause/resume/shutdown | `[x]` | `cargo test -p application` |
| ASOS-016 | P1 | Tauri 2 shell (`apps/desktop/src-tauri`) & command contracts | Complete command modules, `AppState`, event bridge to frontend, capabilities & `tauri.conf.json` | `[x]` | `cargo clippy -p ai-sales-os-desktop -- -D warnings` |
| ASOS-017 | P1 | React + TypeScript + Vite + Tailwind desktop UI | Collapsible sidebar with all 12 views, live worker/pause controls, global emergency stop, typed invoke bridge | `[x]` | `cd apps/desktop && pnpm build` |
| ASOS-018 | QA | End-to-end SRS acceptance test suite (`crates/application/tests/srs_acceptance.rs`) | Core SRS acceptance scenarios covered (dedup, compliance, approval hash, reconciliation, stop rules, recovery, WAL backup) | `[x]` | `cargo test -p application --test srs_acceptance` (6/6 pass) |
| ASOS-019 | QA | Final verification, clippy check, ticket sign-off & push | Zero warnings/errors under `-D warnings`, all commits pushed to private `srj101/ai-sales-os` | `[x]` | `git push origin main` |

## Follow-On Backlog (Next Milestone)

- `[ ]` **ASOS-020 (P4):** Implement live Google OAuth 2 PKCE flow and real `lettre` SMTP transport wiring using Keychain credentials.
- `[ ]` **ASOS-021 (P6):** Implement live `async-imap` TLS inbox sync adapter feeding `InboxService::ingest_reply`.
- `[ ]` **ASOS-022 (P5):** Build full rich-text / HTML email studio, merge-field preview, desktop/mobile preview, and sequence builder UI screens.
- `[ ]` **ASOS-023 (P7):** Add macOS memory-pressure polling to auto-throttle optional local Ollama and browser sidecar concurrency.
- `[ ]` **ASOS-024 (P2):** Add Playwright browser sidecar wrapper (single-instance bounded) for permitted dynamic directory research.

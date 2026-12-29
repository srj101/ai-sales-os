# AI Sales OS — Engineering Ticket Tracker

Status legend: `[ ]` todo · `[~]` in progress · `[x]` done · `[!]` blocked

| ID | Phase | Title | Acceptance Criteria | Status | Verification |
| --- | --- | --- | --- | --- | --- |
| ASOS-001 | P1 | Initialize private repo & architecture docs | Repo `srj101/ai-sales-os` private, SRS/Arch/DB/Commands/Security/Implementation docs & tracker committed | `[x]` | `gh repo view srj101/ai-sales-os` |
| ASOS-002 | P1 | Scaffold 23-crate Cargo workspace & manifests | All 23 crates + `apps/desktop/src-tauri` declared in workspace, acyclic dependency graph | `[~]` | `cargo metadata --no-deps` |
| ASOS-003 | P1 | Typed Rust `domain` crate | All entities, enums, state machines, traits, approval hash, company normalization, unit tests | `[ ]` | `cargo test -p domain` |
| ASOS-004 | P1 | SQLite schema migrations (0001, 0002, 0003 FTS5) | All core + CRM + assets + AI + approvals + analytics + FTS5 tables migrate cleanly with WAL & FKs | `[ ]` | `cargo test -p database` |
| ASOS-005 | P1 | `database` pool, pragmas, repositories & FTS5 search | Single-writer friendly pool, CRUD repos for companies/contacts/jobs/campaigns/compliance/CRM/analytics | `[ ]` | `cargo test -p database` |
| ASOS-006 | P1 | `security` crate (Keychain, SSRF, attachments, redact, HTML) | Blocks private/metadata URLs, enforces file limits, redacts secrets, Keychain + in-memory test store | `[ ]` | `cargo test -p security` |
| ASOS-007 | P1 | `notifications` event bus | Typed `AppEvent` enum matching Tauri event names, broadcast channel, macOS notifier trait | `[ ]` | `cargo test -p notifications` |
| ASOS-008 | P1 | `job_engine` Tokio supervisor & durable queue | Idempotency, priority, retries + jitter, leases, crash recovery, shutdown -> PAUSED, global/send pause | `[ ]` | `cargo test -p job_engine` |
| ASOS-009 | P2 | `discovery` & `crawler` crates | Canonical dedup, CSV import, source adapter trait, SSRF-safe HTTP fetcher + `scraper` extractor | `[ ]` | `cargo test -p discovery -p crawler` |
| ASOS-010 | P3 | `ai_engine`, `company_intelligence`, `opportunity_engine` | Provider trait (OpenAI-compat/Anthropic/Ollama), evidence validation (fact vs hypothesis), scoring | `[ ]` | `cargo test -p ai_engine -p company_intelligence -p opportunity_engine` |
| ASOS-011 | P3 | `contact_intelligence` & `email_verification` | Decision-maker role scoring, syntax/disposable/MX verification records | `[ ]` | `cargo test -p contact_intelligence -p email_verification` |
| ASOS-012 | P4 | `compliance` & `domain_health` crates | CAN-SPAM/UK PECR/CASL/AU Spam Act rules, suppression override, SPF/DKIM/DMARC/MX evaluation | `[ ]` | `cargo test -p compliance -p domain_health` |
| ASOS-013 | P4/P5 | `email_engine`, `campaign_engine`, `sequence_engine` | Approval hash lock, invalidation on edit, pre-send guard, ambiguous send reconciliation, reply/bounce stop | `[ ]` | `cargo test -p email_engine -p campaign_engine -p sequence_engine` |
| ASOS-014 | P6 | `inbox_engine`, `crm`, `asset_manager`, `analytics` | Reply classification + auto-stop hook, deal stage transitions, asset limits, dashboard/pipeline metrics | `[ ]` | `cargo test -p inbox_engine -p crm -p asset_manager -p analytics` |
| ASOS-015 | P1 | `infrastructure` & `application` orchestration | `AppPaths`, config loader, `AppServices` facade, lifecycle start/pause/resume/shutdown | `[ ]` | `cargo test -p infrastructure -p application` |
| ASOS-016 | P1 | Tauri 2 shell (`apps/desktop/src-tauri`) & command contracts | Complete command modules, `AppState`, event bridge to frontend, capabilities & `tauri.conf.json` | `[ ]` | `cargo check -p ai-sales-os-desktop` |
| ASOS-017 | P1 | React + TypeScript + Vite + Tailwind desktop UI | Collapsible sidebar with all 12 views, live worker/pause controls, global emergency stop, typed invoke bridge | `[ ]` | `cd apps/desktop && pnpm build` |
| ASOS-018 | QA | End-to-end SRS acceptance test suite (`tests/`) | All 17 SRS acceptance scenarios covered and passing | `[ ]` | `cargo test --workspace` |
| ASOS-019 | QA | Final verification, clippy/fmt check, ticket sign-off & push | Zero errors, all commits pushed to private `srj101/ai-sales-os` | `[ ]` | `git push origin main` |

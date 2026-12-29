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

## Follow-On Milestone (Full Completion)

| ID | Phase | Title | Acceptance Criteria | Status | Verification |
| --- | --- | --- | --- | --- | --- |
| ASOS-020 | P4 | Live `lettre` SMTP + Gmail OAuth 2 PKCE & REST adapter | Real SMTP TLS send/test using Keychain secret, PKCE generator, Gmail API sender & token refresh | `[x]` | `cargo test -p email_engine` |
| ASOS-021 | P6 | Live TLS IMAP sync adapter & reply triage | Pure-Rust `tokio-rustls` (`aws-lc-rs`) IMAP client parses unseen replies into `InboxService::ingest_reply` | `[x]` | `cargo test -p inbox_engine` |
| ASOS-022 | P5 | Rich email composer backend (merge fields, spam check, video cards, drafts, sequences, templates) | Safe merge rendering, spam/content rules, YouTube/Loom thumbnail card HTML, full template/sequence CRUD | `[x]` | `cargo test -p email_engine` + `srs_07` |
| ASOS-023 | P7 | macOS memory-pressure monitor & auto-throttle | Reads real macOS `vm_stat`/memory info, surfaces pressure in `SystemHealth`, throttles local AI | `[x]` | `cargo test -p infrastructure` + `srs_07` |
| ASOS-024 | P2 | Optional single-instance Playwright sidecar wrapper | SSRF-checked, semaphore(1)-bounded, timeout-enforced wrapper with graceful shutdown | `[x]` | `cargo test -p crawler` |
| ASOS-025 | P1–P6 | Complete `AppServices` use cases, job handlers & Tauri commands | All SRS commands wired (contacts, opportunities, compliance, email, Gmail, SMTP, domains, campaigns, sequences, inbox, CRM, assets, AI, backup) | `[x]` | `cargo clippy --workspace --all-targets -- -D warnings` |
| ASOS-026 | UI | Complete interactive 13-view React desktop UI | Zero placeholder screens; full CRUD, email composer/preview, 11-stage Kanban pipeline, DNS table, AI settings, emergency stop | `[x]` | `cd apps/desktop && pnpm build` |
| ASOS-027 | QA | Expanded E2E tests + preview check + macOS `.app` build | All Rust tests (including 7 SRS E2E tests), strict clippy, frontend build, HTTP 200 preview check, and native `AI Sales OS.app` bundle built cleanly | `[x]` | `pnpm tauri build --debug --bundles app` |
| ASOS-028 | QA | Final ticket sign-off & push to private repo | All tickets `[x]`, clean layered commits pushed to `srj101/ai-sales-os` | `[x]` | `git push origin main` |
| ASOS-029 | P2 | Continuous lead discovery scheduler & `discovery_paused` control | Auto-queues durable discovery jobs on an interval whenever app is open & unpaused; stops cleanly on exit | `[x]` | `cargo test --workspace` (`srs_08`) |
| ASOS-030 | P2 | Discovery sources CRUD + Lead Quality Gate + permitted search APIs | Supports `google_places`, `google_custom_search`, `brave_search`, `serper_search`, `public_json_feed`, `public_directory_page`; filters junk/platform/spam domains & auto-queues research | `[x]` | `cargo test -p discovery` + `srs_08` |
| ASOS-031 | UI | Continuous Discovery panel, Source Manager & live streaming log console | Start/Stop buttons, progress bar, real-time Tauri event stream console, interval selector, quality slider | `[x]` | `cd apps/desktop && pnpm build` |
| ASOS-032 | QA | Automated macOS release script, install `/Applications`, push & publish `v0.1.1` | `scripts/release-macos.sh` builds DMG, updates `/Applications/AI Sales OS.app`, pushes tag & publishes GitHub Release `v0.1.1` | `[x]` | `gh release view v0.1.1` |
| ASOS-033 | P2 | Global rotating markets (all major countries, states & cities) | Curated global catalog across NA, Europe, APAC, Middle East & LATAM with persisted rotation cursor & region filter | `[x]` | `cargo test -p discovery` |
| ASOS-034 | P2 | Free zero-key discovery adapters seeded by default | Auto-seeds `osm_overpass`, `hn_algolia`, `wikidata_companies`, `github_orgs` (all zero-key, permitted public APIs) | `[x]` | `cargo test -p discovery` + `srs_08` |
| ASOS-035 | P2/UI | Deep live streaming discovery logs, 1-click Gmail browser OAuth & free API hub | Step-by-step `discovery:progress` events, filterable console, `connect_gmail_browser` loopback PKCE flow, `open_external_url` links | `[x]` | `cargo test -p email_engine` + `pnpm build` |
| ASOS-036 | QA | Verify, bump `v0.1.2`, auto-install to `/Applications`, push & publish release | Strict clippy + tests pass, `/Applications/AI Sales OS.app` updated to `0.1.2`, GitHub Release `v0.1.2` live | `[x]` | `gh release view v0.1.2` |
| ASOS-037 | UI/Brand | Custom anodized graphite radar squircle app icon (`v0.1.3`) | Icon generated & expanded to `.icns`/`.ico`/PNGs, Dock refreshed | `[x]` | `gh release view v0.1.3` |
| ASOS-038 | P2 | Wikidata country Q-IDs, OSM B2B filter & mirror failover (`v0.1.4`) | `<1s` Wikidata response, gov/edu/coworking filtering | `[x]` | `gh release view v0.1.4` |
| ASOS-039 | P3 | Rich Buyer Dossier migration & multi-page extractor (`v0.1.5`) | `0004_rich_lead_dossier.sql`, phones/emails/tech/growth/JSON-LD dossier UI | `[x]` | `gh release view v0.1.5` |
| ASOS-040 | P2 | Polite rate limiter (`robots.txt`, jitter, 429/403 backoff) (`v0.1.6`) | Shared `PoliteLimiter` + calmer worker/interval defaults | `[x]` | `gh release view v0.1.6` |
| ASOS-041 | P3 | Multi-stage email bounce-risk validation & Ollama qualification (`v0.1.7`) | Disposable/typo/role/Null MX/MX/SMTP `RCPT TO`, `is_qualified`/`fit_score`, named contact dedup | `[x]` | `gh release view v0.1.7` |
| ASOS-042 | P1-P4 | Auto-start Ollama, Settings API key hub, people-first discovery & green-signal ready list (`v0.1.8`) | Managed `ollama serve`, Keychain hub (Serper/Brave/Places/Groq), DOM/prose/Serper CEO lookup, background verify+legal sweep & Curated Ready List | `[x]` | `gh release view v0.1.8` |
| ASOS-043 | P3-P7 | Complete final SRS gaps (`v0.1.9`) | Auto-linked opportunities, AI email writer/critic & reply drafter, background sequence runner + step editor, 5-min inbox sync, daily auto-backup, test email, Agency Profile/ICP editor, XLSX import | `[x]` | `gh release view v0.1.9` |
| ASOS-044 | QA | Live DB backfill & compliance/quality hardening (`v0.1.10`) | Backfilled 433 opportunities, fixed `us_can_spam` case, EU full country names, placeholder/`.int`/listicle filters | `[x]` | `gh release view v0.1.10` |
| ASOS-045 | P6 | Meetings & Calendar module (`v0.1.11`) | Schedule meetings, booking link, agenda filters, Join ↗, RFC 5545 `.ics` export, Inbox jump | `[x]` | `gh release view v0.1.11` |
| ASOS-046 | P4 | City-prefix/paren jurisdiction parsing & placeholder blocklist (`v0.1.12`) | `"Fremont, US"` → `us_can_spam`, `"Sora (FR)"` → `eu_gdpr`, stale `other` checks re-evaluated | `[x]` | `gh release view v0.1.12` |
| ASOS-047 | QA/UI | Groq `openai/gpt-oss-120b` fix, AI Test/Delete, warning logs, clickable KPIs & local attachment import (`v0.1.13`) | Verified live Groq HTTP 200 & Serper HTTP 200, zero silent LLM errors, clickable Overview cards, Asset importer | `[x]` | `gh release view v0.1.13` |
| ASOS-048 | QA | Block `u003e`/`tempmail.*` leaks & enforce full role prefixes in Curated Ready list (`v0.1.14`) | Clean green list, expanded disposable blocklist | `[x]` | `gh release view v0.1.14` |
| ASOS-049 | Runtime | Expired-lease reaper, 110s job timeout, orphaned `llama-server` cleanup (`v0.1.15`) | Reclaimed 4.4 GB RAM, 0 stuck jobs | `[x]` | `gh release view v0.1.15` |
| ASOS-050 | Security/Runtime | Cached macOS Keychain + `spawn_blocking` timeout preventing `SecurityAgent` Tokio deadlock (`v0.1.16`) | Zero blocked Tokio worker threads even during Keychain prompts | `[x]` | `gh release view v0.1.16` |
| ASOS-051 | P3/AI | Precision LinkedIn snippet relevance filter + Groq `qwen/qwen3.8-27b` default (`v0.1.17`) | Eliminates false-positive LinkedIn matches, blocks intern/retired titles, returns clean non-empty JSON drafts | `[x]` | `gh release view v0.1.17` |

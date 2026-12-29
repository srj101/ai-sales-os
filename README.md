# AI Sales OS

Local-first, Rust-powered desktop sales automation platform optimized for a **16 GB Mac mini (Apple M-series Pro)**.

Background workers run **only while the application is open** — no LaunchAgent, no daemon, no VPS, no hosted backend, and no Redis. When you quit, workers stop safely and persist state to SQLite. When you reopen, unfinished jobs recover automatically.

## Stack

- **Desktop shell:** Tauri 2
- **Backend:** Rust workspace (23 domain-isolated crates) + Tokio async runtime
- **Frontend:** React + TypeScript + Vite + Tailwind CSS
- **Persistence:** SQLite (WAL mode, SQLx migrations, FTS5 full-text search)
- **Secrets:** macOS Keychain (`keyring` crate with pluggable `SecretStore` trait)
- **Email:** Lettre (SMTP/TLS) + Gmail API OAuth + `async-imap`
- **DNS & Verification:** Hickory DNS (`hickory-resolver`)
- **HTTP & Parsing:** Reqwest (`rustls-tls`) + `scraper`
- **AI:** Hybrid provider abstraction (Cloud APIs + optional Ollama local provider)
- **Observability:** `tracing` with secret redaction

## Local Data Directory

```text
~/Library/Application Support/AISalesOS/
├── database/
│   ├── sales-os.sqlite
│   └── backups/
├── assets/
│   ├── attachments/
│   ├── images/
│   ├── videos/
│   ├── thumbnails/
│   ├── documents/
│   └── demos/
├── research/
├── exports/
├── logs/
├── cache/
└── config/
```

## Workspace Layout

- `apps/desktop/` — React + Vite + Tailwind UI and `src-tauri/` Tauri 2 shell
- `crates/` — 23 modular Rust crates (see [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md))
- `migrations/` — SQLx SQLite migrations (WAL, normalized entities, FTS5 search)
- `tests/` — Cross-crate end-to-end integration tests
- `scripts/` — Helper scripts for development, checks, and backups
- `docs/` — SRS, architecture, database, commands, security, implementation plan, and [ticket tracker](docs/TICKETS.md)

## Quick Start

```bash
# Check & test the entire Rust workspace
cargo test --workspace

# Check frontend build
cd apps/desktop && pnpm install && pnpm build

# Run Tauri desktop app in dev mode
cd apps/desktop && pnpm tauri dev
```

## Engineering Foundations Implemented

1. Clean 23-crate Rust workspace with acyclic layered dependency graph
2. Normalized SQLite schema with WAL, foreign keys, FTS5 full-text search, and idempotent migrations
3. Tokio background supervisor with durable jobs, leases, retries with jitter, global pause, and safe shutdown/recovery
4. SSRF-safe crawler, attachment validator, secret redaction, and macOS Keychain `SecretStore`
5. Evidence-first research & opportunity validation (verified fact vs. hypothesis)
6. Jurisdiction-aware compliance & eligibility engine (CAN-SPAM, UK PECR/GDPR, CASL, Australia Spam Act)
7. Approval-hash locking & ambiguous send reconciliation in the email/campaign/sequence engines
8. Tauri 2 desktop shell with typed command contracts, event bus, and Mac-friendly local control UI

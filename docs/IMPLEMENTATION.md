# AI Sales OS — Implementation Roadmap

1. **Phase 1 — Desktop foundation** *(this implementation package)*
   - 23-crate Rust workspace + acyclic dependency graph
   - Complete SQLite migrations (WAL, FTS5, normalized tables)
   - Keychain `SecretStore`, SSRF validator, attachment validator, secret redaction
   - Tokio `JobSupervisor` with durable queue, leases, retry backoff, shutdown, recovery
   - Tauri 2 shell, typed command contracts, event bridge, desktop UI skeleton
2. **Phase 2 — Lead discovery**
   - Source adapters, Google Places API adapter, public directory discovery, CSV importer
   - SSRF-safe website crawler + HTML text extractor
   - Canonical domain normalization & deduplication
3. **Phase 3 — Intelligence engine**
   - Company research orchestrator & evidence extraction
   - Service matching & fact-vs-hypothesis opportunity validator
   - Decision-maker discovery & Hickory DNS email verification
4. **Phase 4 — Email infrastructure**
   - Gmail OAuth adapter + Lettre SMTP/IMAP configuration
   - Domain health diagnostics (MX, SPF, DKIM, DMARC)
   - Jurisdiction compliance & suppression engine
5. **Phase 5 — Campaigns & sequences**
   - Campaign builder, approval hash locking, multi-step sequences, reconciliation
6. **Phase 6 — Unified inbox & CRM**
   - Thread sync, AI reply classification, auto-stop on reply/unsubscribe/bounce
   - Deals, stage transition validator, tasks, notes, meetings
7. **Phase 7 — Advanced intelligence & polish**
   - Asset manager, analytics rollups, optional Ollama integration, memory-pressure throttling

# AI Sales OS — Technical SRS

## Target Deployment

- **Device:** Mac mini
- **Processor:** Apple M-series Pro (arm64)
- **Memory:** 16 GB unified RAM
- **Execution model:** Foreground-scoped — background workers run **only while the app is open**
- **Backend hosting:** None (local-first)
- **Persistent storage:** Local SQLite (WAL) + filesystem under `~/Library/Application Support/AISalesOS/`
- **External connectivity:** Only when required (API calls, crawling, DNS, email/IMAP)

## Service Categories Supported

1. AI agents and business process automation
2. Custom software and SaaS development
3. Website and mobile application development
4. AI integration and LLM-powered systems
5. Data engineering, APIs and integrations
6. Web scraping, data collection and analytics

Each service carries its own ICP, qualification criteria, opportunity signals, proof points / case studies, pricing guidance, and pitch strategy.

## Core Operating Workflow

1. Discover businesses (permitted APIs, directories, websites, CSV/XLSX imports)
2. Research companies (products, tech, hiring, growth indicators, operational signals)
3. Identify opportunities (service match with attached verified evidence)
4. Find decision-makers (founders, CTOs, CEOs, ops leaders)
5. Verify & qualify contacts (email verification **separately** from legal eligibility)
6. Generate personalized outreach (evidence-backed draft)
7. Review & approve (lead, recipient, campaign, final version-locked email)
8. Send & follow up (approved sequences, reply monitoring, automatic stop rules)
9. Manage conversations & deals (unified inbox, reply classification, CRM pipeline)

## Memory Budget Targets (16 GB Unified RAM)

| Component | Target RAM |
| --- | --- |
| macOS & system services | 3–4 GB |
| Tauri + React UI | 300–700 MB |
| Rust core & workers | 300–700 MB |
| SQLite & indexing | 100–300 MB |
| Browser automation (optional) | 500 MB–1.5 GB |
| Local AI model (optional, off by default) | 2–5 GB |
| Safety margin | 2–3 GB |

## Default Concurrency Limits

- Discovery: `2`
- Website crawling: `4`
- Company research: `3`
- Contact discovery: `2`
- Email verification: `2`
- AI generation: `2`
- Browser automation: `1`
- Email sending: `1` (overridden by provider quotas)
- Inbox sync: `2`

## Key Design Rules

- Discovering or verifying an email address **never** grants permission to send marketing email. Every recipient requires a separate jurisdiction-aware eligibility check (`CAN-SPAM`, `UK PECR/GDPR`, `CASL`, `Australia Spam Act`).
- Every opportunity distinguishes between a **verified observation** and an **AI-generated hypothesis**.
- Draft approval computes a SHA-256 hash (`approved_version_hash`). Any edit invalidates approval.
- Ambiguous SMTP/API send timeouts enter `reconciliation_required` instead of blind retry.
- Secrets never live in SQLite or logs; only macOS Keychain references are stored.

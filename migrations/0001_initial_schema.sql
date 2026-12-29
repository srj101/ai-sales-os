-- AI Sales OS: Core Initial Schema (SQLite WAL + Foreign Keys)

-- A. Agency and services
CREATE TABLE IF NOT EXISTS agency_profiles (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    website TEXT,
    description TEXT,
    positioning TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS services (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    category TEXT NOT NULL,
    description TEXT,
    ideal_customer_profile TEXT,
    pricing_guidance TEXT,
    proof_points_json TEXT,
    active INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS service_criteria (
    id TEXT PRIMARY KEY,
    service_id TEXT NOT NULL REFERENCES services(id) ON DELETE CASCADE,
    industry TEXT,
    company_size_min INTEGER,
    company_size_max INTEGER,
    required_signals_json TEXT,
    excluded_signals_json TEXT
);

-- B. Discovery and companies
CREATE TABLE IF NOT EXISTS discovery_sources (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    source_type TEXT NOT NULL,
    configuration_json TEXT,
    enabled INTEGER NOT NULL DEFAULT 1,
    last_run_at TEXT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS discovery_runs (
    id TEXT PRIMARY KEY,
    source_id TEXT REFERENCES discovery_sources(id) ON DELETE SET NULL,
    status TEXT NOT NULL,
    started_at TEXT,
    completed_at TEXT,
    records_found INTEGER NOT NULL DEFAULT 0,
    records_imported INTEGER NOT NULL DEFAULT 0,
    error_message TEXT
);

CREATE TABLE IF NOT EXISTS discovered_records (
    id TEXT PRIMARY KEY,
    run_id TEXT REFERENCES discovery_runs(id) ON DELETE SET NULL,
    source_id TEXT REFERENCES discovery_sources(id) ON DELETE SET NULL,
    raw_name TEXT NOT NULL,
    raw_website TEXT,
    raw_payload_json TEXT,
    matched_company_id TEXT,
    dedup_status TEXT NOT NULL DEFAULT 'pending',
    discovered_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS companies (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    normalized_name TEXT NOT NULL,
    website TEXT,
    primary_domain TEXT,
    description TEXT,
    industry TEXT,
    country TEXT,
    city TEXT,
    employee_range TEXT,
    company_type TEXT,
    linkedin_url TEXT,
    source_status TEXT NOT NULL DEFAULT 'discovered',
    lead_score REAL NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_company_domain
ON companies(primary_domain)
WHERE primary_domain IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_company_normalized_name
ON companies(normalized_name);

CREATE INDEX IF NOT EXISTS idx_company_score
ON companies(lead_score DESC);

CREATE TABLE IF NOT EXISTS company_domains (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    domain TEXT NOT NULL UNIQUE,
    is_primary INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS company_sources (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    source_id TEXT REFERENCES discovery_sources(id) ON DELETE SET NULL,
    source_url TEXT,
    source_type TEXT,
    evidence_json TEXT,
    discovered_at TEXT NOT NULL
);

-- C. Research and opportunity intelligence
CREATE TABLE IF NOT EXISTS research_reports (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    status TEXT NOT NULL,
    summary TEXT,
    business_model TEXT,
    products_json TEXT,
    technology_json TEXT,
    growth_signals_json TEXT,
    pain_points_json TEXT,
    research_version INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    completed_at TEXT
);

CREATE INDEX IF NOT EXISTS idx_research_company
ON research_reports(company_id);

CREATE TABLE IF NOT EXISTS research_findings (
    id TEXT PRIMARY KEY,
    report_id TEXT NOT NULL REFERENCES research_reports(id) ON DELETE CASCADE,
    category TEXT NOT NULL,
    title TEXT NOT NULL,
    detail TEXT,
    confidence REAL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS research_evidence (
    id TEXT PRIMARY KEY,
    report_id TEXT NOT NULL REFERENCES research_reports(id) ON DELETE CASCADE,
    finding_type TEXT NOT NULL,
    statement TEXT NOT NULL,
    source_url TEXT NOT NULL,
    excerpt TEXT,
    confidence REAL,
    evidence_type TEXT NOT NULL,
    captured_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS opportunities (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    service_id TEXT NOT NULL REFERENCES services(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    problem_hypothesis TEXT,
    proposed_solution TEXT,
    relevance_score REAL NOT NULL DEFAULT 0,
    evidence_score REAL NOT NULL DEFAULT 0,
    estimated_value TEXT,
    status TEXT NOT NULL DEFAULT 'identified',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_opportunities_company
ON opportunities(company_id);

CREATE TABLE IF NOT EXISTS opportunity_evidence (
    opportunity_id TEXT NOT NULL REFERENCES opportunities(id) ON DELETE CASCADE,
    evidence_id TEXT NOT NULL REFERENCES research_evidence(id) ON DELETE CASCADE,
    PRIMARY KEY (opportunity_id, evidence_id)
);

-- D. Contacts and compliance
CREATE TABLE IF NOT EXISTS contacts (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    first_name TEXT,
    last_name TEXT,
    full_name TEXT,
    job_title TEXT,
    seniority TEXT,
    email TEXT,
    email_status TEXT,
    linkedin_url TEXT,
    country TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_contacts_company
ON contacts(company_id);

CREATE INDEX IF NOT EXISTS idx_contacts_email
ON contacts(email);

CREATE TABLE IF NOT EXISTS contact_sources (
    id TEXT PRIMARY KEY,
    contact_id TEXT NOT NULL REFERENCES contacts(id) ON DELETE CASCADE,
    source_url TEXT NOT NULL,
    source_type TEXT,
    evidence TEXT,
    discovered_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS email_verifications (
    id TEXT PRIMARY KEY,
    contact_id TEXT NOT NULL REFERENCES contacts(id) ON DELETE CASCADE,
    email TEXT NOT NULL,
    status TEXT NOT NULL,
    provider TEXT,
    checked_at TEXT NOT NULL,
    details_json TEXT
);

CREATE TABLE IF NOT EXISTS consent_records (
    id TEXT PRIMARY KEY,
    contact_id TEXT REFERENCES contacts(id) ON DELETE SET NULL,
    email TEXT NOT NULL,
    jurisdiction TEXT,
    legal_basis TEXT,
    evidence TEXT,
    recorded_at TEXT NOT NULL,
    expires_at TEXT
);

CREATE TABLE IF NOT EXISTS suppressions (
    id TEXT PRIMARY KEY,
    email_normalized TEXT NOT NULL UNIQUE,
    reason TEXT NOT NULL,
    source TEXT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS eligibility_checks (
    id TEXT PRIMARY KEY,
    contact_id TEXT NOT NULL REFERENCES contacts(id) ON DELETE CASCADE,
    campaign_id TEXT,
    result TEXT NOT NULL,
    jurisdiction TEXT,
    legal_basis TEXT,
    reason TEXT,
    checked_at TEXT NOT NULL
);

-- E. Email accounts and domains
CREATE TABLE IF NOT EXISTS email_accounts (
    id TEXT PRIMARY KEY,
    email_address TEXT NOT NULL UNIQUE,
    provider_type TEXT NOT NULL,
    auth_type TEXT NOT NULL,
    keychain_reference TEXT,
    smtp_host TEXT,
    smtp_port INTEGER,
    imap_host TEXT,
    imap_port INTEGER,
    status TEXT NOT NULL DEFAULT 'disconnected',
    daily_limit INTEGER,
    last_successful_send TEXT,
    last_sync_at TEXT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS domains (
    id TEXT PRIMARY KEY,
    domain_name TEXT NOT NULL UNIQUE,
    status TEXT NOT NULL DEFAULT 'unchecked',
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS dns_checks (
    id TEXT PRIMARY KEY,
    domain_id TEXT NOT NULL REFERENCES domains(id) ON DELETE CASCADE,
    record_type TEXT NOT NULL,
    record_name TEXT,
    expected_value TEXT,
    observed_value TEXT,
    status TEXT NOT NULL,
    checked_at TEXT NOT NULL
);

-- F. Campaigns and sequences
CREATE TABLE IF NOT EXISTS campaigns (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'draft',
    service_id TEXT REFERENCES services(id) ON DELETE SET NULL,
    sender_account_id TEXT REFERENCES email_accounts(id) ON DELETE SET NULL,
    target_country TEXT,
    target_industry TEXT,
    settings_json TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS campaign_targets (
    id TEXT PRIMARY KEY,
    campaign_id TEXT NOT NULL REFERENCES campaigns(id) ON DELETE CASCADE,
    contact_id TEXT NOT NULL REFERENCES contacts(id) ON DELETE CASCADE,
    status TEXT NOT NULL DEFAULT 'pending_review',
    approved_at TEXT,
    UNIQUE(campaign_id, contact_id)
);

CREATE TABLE IF NOT EXISTS email_templates (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    subject TEXT,
    html_body TEXT,
    text_body TEXT,
    version INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS sequences (
    id TEXT PRIMARY KEY,
    campaign_id TEXT NOT NULL REFERENCES campaigns(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    active INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS sequence_steps (
    id TEXT PRIMARY KEY,
    sequence_id TEXT NOT NULL REFERENCES sequences(id) ON DELETE CASCADE,
    step_order INTEGER NOT NULL,
    action_type TEXT NOT NULL,
    delay_seconds INTEGER NOT NULL DEFAULT 0,
    configuration_json TEXT,
    UNIQUE(sequence_id, step_order)
);

CREATE TABLE IF NOT EXISTS sequence_enrollments (
    id TEXT PRIMARY KEY,
    sequence_id TEXT NOT NULL REFERENCES sequences(id) ON DELETE CASCADE,
    contact_id TEXT NOT NULL REFERENCES contacts(id) ON DELETE CASCADE,
    current_step INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'pending',
    next_execution_at TEXT,
    created_at TEXT NOT NULL,
    UNIQUE(sequence_id, contact_id)
);

-- G. Outbound messages and inbox
CREATE TABLE IF NOT EXISTS outbound_messages (
    id TEXT PRIMARY KEY,
    campaign_id TEXT REFERENCES campaigns(id) ON DELETE SET NULL,
    contact_id TEXT NOT NULL REFERENCES contacts(id) ON DELETE CASCADE,
    account_id TEXT NOT NULL REFERENCES email_accounts(id) ON DELETE RESTRICT,
    subject TEXT,
    html_body TEXT,
    text_body TEXT,
    status TEXT NOT NULL DEFAULT 'draft',
    approved_version_hash TEXT,
    approved_at TEXT,
    scheduled_at TEXT,
    sent_at TEXT,
    provider_message_id TEXT,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_outbound_status
ON outbound_messages(status, scheduled_at);

CREATE TABLE IF NOT EXISTS send_attempts (
    id TEXT PRIMARY KEY,
    message_id TEXT NOT NULL REFERENCES outbound_messages(id) ON DELETE CASCADE,
    attempt_number INTEGER NOT NULL,
    status TEXT NOT NULL,
    started_at TEXT NOT NULL,
    completed_at TEXT,
    provider_response TEXT,
    error_message TEXT,
    UNIQUE(message_id, attempt_number)
);

CREATE TABLE IF NOT EXISTS email_threads (
    id TEXT PRIMARY KEY,
    contact_id TEXT REFERENCES contacts(id) ON DELETE SET NULL,
    provider_thread_id TEXT,
    subject TEXT,
    last_message_at TEXT,
    status TEXT NOT NULL DEFAULT 'open'
);

CREATE TABLE IF NOT EXISTS inbound_messages (
    id TEXT PRIMARY KEY,
    thread_id TEXT NOT NULL REFERENCES email_threads(id) ON DELETE CASCADE,
    provider_message_id TEXT NOT NULL UNIQUE,
    sender TEXT,
    recipient TEXT,
    subject TEXT,
    body_text TEXT,
    body_html TEXT,
    received_at TEXT NOT NULL,
    classification TEXT,
    classification_confidence REAL,
    requires_review INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE IF NOT EXISTS email_events (
    id TEXT PRIMARY KEY,
    message_id TEXT REFERENCES outbound_messages(id) ON DELETE SET NULL,
    event_type TEXT NOT NULL,
    event_time TEXT NOT NULL,
    metadata_json TEXT
);

-- H. Jobs and audit logs
CREATE TABLE IF NOT EXISTS jobs (
    id TEXT PRIMARY KEY,
    job_type TEXT NOT NULL,
    payload_json TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'queued',
    priority INTEGER NOT NULL DEFAULT 5,
    attempts INTEGER NOT NULL DEFAULT 0,
    max_attempts INTEGER NOT NULL DEFAULT 5,
    scheduled_at TEXT NOT NULL,
    started_at TEXT,
    completed_at TEXT,
    lease_until TEXT,
    last_error TEXT,
    idempotency_key TEXT UNIQUE,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_jobs_ready
ON jobs(status, priority, scheduled_at);

CREATE TABLE IF NOT EXISTS job_attempts (
    id TEXT PRIMARY KEY,
    job_id TEXT NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
    attempt_number INTEGER NOT NULL,
    started_at TEXT NOT NULL,
    completed_at TEXT,
    status TEXT NOT NULL,
    error_message TEXT
);

CREATE TABLE IF NOT EXISTS audit_logs (
    id TEXT PRIMARY KEY,
    action TEXT NOT NULL,
    entity_type TEXT,
    entity_id TEXT,
    details_json TEXT,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_audit_created
ON audit_logs(created_at DESC);

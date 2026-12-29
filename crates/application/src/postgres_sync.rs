use crate::{get_secret_nonblocking, AppServices};
use database::Database;
use domain::{now_iso, DomainError, DomainResult, SecretStore};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::postgres::PgPoolOptions;
use sqlx::{PgPool, Row};
use std::sync::Arc;
use std::time::Duration;

const KC_POSTGRES_URL: &str = "backup/postgres-url";
const SETTINGS_KEY: &str = "postgres_sync_config";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct PostgresSyncMeta {
    #[serde(default = "default_true")]
    pub auto_sync_enabled: bool,
    pub last_sync_at: Option<String>,
    pub last_error: Option<String>,
    pub companies_synced: u64,
    pub contacts_synced: u64,
    pub opportunities_synced: u64,
    pub total_rows_synced: u64,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PostgresSyncStatus {
    pub configured: bool,
    pub auto_sync_enabled: bool,
    pub host_preview: Option<String>,
    pub last_sync_at: Option<String>,
    pub last_error: Option<String>,
    pub companies_synced: u64,
    pub contacts_synced: u64,
    pub opportunities_synced: u64,
    pub total_rows_synced: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostgresSyncResult {
    pub companies: u64,
    pub contacts: u64,
    pub opportunities: u64,
    pub research_reports: u64,
    pub email_verifications: u64,
    pub eligibility_checks: u64,
    pub consent_records: u64,
    pub suppressions: u64,
    pub crm_rows: u64,
    pub total_rows: u64,
    pub synced_at: String,
}

/// Strips any user:password credentials out of Postgres URLs / error messages before logging or UI display.
pub fn sanitize_pg_error(raw: &str) -> String {
    let mut out = raw.to_string();
    for scheme in ["postgres://", "postgresql://"] {
        let mut cursor = 0usize;
        while let Some(rel) = out[cursor..].find(scheme) {
            let after_scheme = cursor + rel + scheme.len();
            if let Some(at_rel) = out[after_scheme..].find('@') {
                out.replace_range(after_scheme..after_scheme + at_rel, "[redacted]");
                cursor = after_scheme + "[redacted]".len() + 1;
            } else {
                cursor = after_scheme;
            }
            if cursor >= out.len() {
                break;
            }
        }
    }
    out
}

fn host_preview_from_url(url: &str) -> Option<String> {
    let parsed = url.split_once('@').map(|(_, rest)| rest).unwrap_or(url);
    let host_part = parsed.split(['/', '?']).next()?.trim();
    if host_part.is_empty() {
        None
    } else {
        Some(host_part.to_string())
    }
}

async fn connect_pg(url: &str) -> DomainResult<PgPool> {
    PgPoolOptions::new()
        .max_connections(2)
        .acquire_timeout(Duration::from_secs(15))
        .connect(url)
        .await
        .map_err(|e| DomainError::Storage(format!("Postgres connection failed: {}", sanitize_pg_error(&e.to_string()))))
}

async fn ensure_mirror_schema(pg: &PgPool) -> DomainResult<()> {
    let ddl = [
        "CREATE TABLE IF NOT EXISTS agency_profiles (id TEXT PRIMARY KEY, name TEXT NOT NULL, website TEXT, description TEXT, positioning TEXT, created_at TEXT NOT NULL, updated_at TEXT NOT NULL)",
        "CREATE TABLE IF NOT EXISTS services (id TEXT PRIMARY KEY, name TEXT NOT NULL, category TEXT NOT NULL, description TEXT, ideal_customer_profile TEXT, pricing_guidance TEXT, proof_points_json TEXT, active BIGINT NOT NULL DEFAULT 1, created_at TEXT NOT NULL)",
        "CREATE TABLE IF NOT EXISTS companies (id TEXT PRIMARY KEY, name TEXT NOT NULL, normalized_name TEXT NOT NULL, website TEXT, primary_domain TEXT, description TEXT, industry TEXT, country TEXT, city TEXT, employee_range TEXT, company_type TEXT, linkedin_url TEXT, source_status TEXT NOT NULL DEFAULT 'discovered', lead_score DOUBLE PRECISION NOT NULL DEFAULT 0, phone TEXT, primary_email TEXT, collection_source TEXT, business_summary TEXT, pain_point TEXT, pitch_summary TEXT, buyer_reason TEXT, created_at TEXT NOT NULL, updated_at TEXT NOT NULL)",
        "CREATE TABLE IF NOT EXISTS contacts (id TEXT PRIMARY KEY, company_id TEXT NOT NULL, first_name TEXT, last_name TEXT, full_name TEXT, job_title TEXT, seniority TEXT, email TEXT, email_status TEXT, phone TEXT, linkedin_url TEXT, country TEXT, created_at TEXT NOT NULL, updated_at TEXT NOT NULL)",
        "CREATE TABLE IF NOT EXISTS research_reports (id TEXT PRIMARY KEY, company_id TEXT NOT NULL, status TEXT NOT NULL, summary TEXT, business_model TEXT, products_json TEXT, technology_json TEXT, growth_signals_json TEXT, pain_points_json TEXT, research_version BIGINT NOT NULL DEFAULT 1, created_at TEXT NOT NULL, completed_at TEXT)",
        "CREATE TABLE IF NOT EXISTS opportunities (id TEXT PRIMARY KEY, company_id TEXT NOT NULL, service_id TEXT NOT NULL, title TEXT NOT NULL, problem_hypothesis TEXT, proposed_solution TEXT, relevance_score DOUBLE PRECISION NOT NULL DEFAULT 0, evidence_score DOUBLE PRECISION NOT NULL DEFAULT 0, estimated_value TEXT, status TEXT NOT NULL DEFAULT 'identified', created_at TEXT NOT NULL, updated_at TEXT NOT NULL)",
        "CREATE TABLE IF NOT EXISTS email_verifications (id TEXT PRIMARY KEY, contact_id TEXT NOT NULL, email TEXT NOT NULL, status TEXT NOT NULL, provider TEXT, checked_at TEXT NOT NULL, details_json TEXT)",
        "CREATE TABLE IF NOT EXISTS eligibility_checks (id TEXT PRIMARY KEY, contact_id TEXT NOT NULL, campaign_id TEXT, result TEXT NOT NULL, jurisdiction TEXT, legal_basis TEXT, reason TEXT, checked_at TEXT NOT NULL)",
        "CREATE TABLE IF NOT EXISTS consent_records (id TEXT PRIMARY KEY, contact_id TEXT, email TEXT NOT NULL, jurisdiction TEXT, legal_basis TEXT, evidence TEXT, recorded_at TEXT NOT NULL, expires_at TEXT)",
        "CREATE TABLE IF NOT EXISTS suppressions (id TEXT PRIMARY KEY, email_normalized TEXT NOT NULL UNIQUE, reason TEXT NOT NULL, source TEXT, created_at TEXT NOT NULL)",
        "CREATE TABLE IF NOT EXISTS campaigns (id TEXT PRIMARY KEY, name TEXT NOT NULL, status TEXT NOT NULL DEFAULT 'draft', service_id TEXT, sender_account_id TEXT, target_country TEXT, target_industry TEXT, settings_json TEXT, created_at TEXT NOT NULL, updated_at TEXT NOT NULL)",
        "CREATE TABLE IF NOT EXISTS deals (id TEXT PRIMARY KEY, company_id TEXT NOT NULL, contact_id TEXT, opportunity_id TEXT, title TEXT NOT NULL, stage TEXT NOT NULL DEFAULT 'new_lead', value_usd DOUBLE PRECISION, probability DOUBLE PRECISION, expected_close_date TEXT, created_at TEXT NOT NULL, updated_at TEXT NOT NULL)",
        "CREATE TABLE IF NOT EXISTS tasks (id TEXT PRIMARY KEY, title TEXT NOT NULL, description TEXT, entity_type TEXT, entity_id TEXT, due_at TEXT, status TEXT NOT NULL DEFAULT 'open', priority BIGINT NOT NULL DEFAULT 3, created_at TEXT NOT NULL)",
        "CREATE TABLE IF NOT EXISTS notes (id TEXT PRIMARY KEY, entity_type TEXT NOT NULL, entity_id TEXT NOT NULL, content TEXT NOT NULL, created_at TEXT NOT NULL)",
        "CREATE TABLE IF NOT EXISTS meetings (id TEXT PRIMARY KEY, deal_id TEXT, contact_id TEXT, title TEXT NOT NULL, scheduled_at TEXT NOT NULL, duration_minutes BIGINT DEFAULT 30, meeting_url TEXT, status TEXT NOT NULL DEFAULT 'scheduled', notes TEXT, created_at TEXT NOT NULL)",
    ];
    for stmt in ddl {
        sqlx::query(stmt)
            .execute(pg)
            .await
            .map_err(|e| DomainError::Storage(format!("Postgres schema error: {}", sanitize_pg_error(&e.to_string()))))?;
    }
    Ok(())
}

/// Idempotently mirrors all local SQLite records into Postgres (`ON CONFLICT (id) DO UPDATE`).
pub async fn run_sqlite_to_postgres_sync(db: &Database, pg_url: &str) -> DomainResult<PostgresSyncResult> {
    let pg = connect_pg(pg_url).await?;
    ensure_mirror_schema(&pg).await?;
    let mut crm_rows = 0u64;

    // 1. agency_profiles
    let rows = sqlx::query("SELECT id, name, website, description, positioning, created_at, updated_at FROM agency_profiles")
        .fetch_all(db.pool()).await.unwrap_or_default();
    for r in &rows {
        let _ = sqlx::query(
            "INSERT INTO agency_profiles (id, name, website, description, positioning, created_at, updated_at)
             VALUES ($1,$2,$3,$4,$5,$6,$7)
             ON CONFLICT (id) DO UPDATE SET name=EXCLUDED.name, website=EXCLUDED.website, description=EXCLUDED.description, positioning=EXCLUDED.positioning, updated_at=EXCLUDED.updated_at",
        )
        .bind(r.get::<String, _>("id"))
        .bind(r.get::<String, _>("name"))
        .bind(r.get::<Option<String>, _>("website"))
        .bind(r.get::<Option<String>, _>("description"))
        .bind(r.get::<Option<String>, _>("positioning"))
        .bind(r.get::<String, _>("created_at"))
        .bind(r.get::<String, _>("updated_at"))
        .execute(&pg).await;
        crm_rows += 1;
    }

    // 2. services
    let rows = sqlx::query("SELECT id, name, category, description, ideal_customer_profile, pricing_guidance, proof_points_json, active, created_at FROM services")
        .fetch_all(db.pool()).await.unwrap_or_default();
    for r in &rows {
        let _ = sqlx::query(
            "INSERT INTO services (id, name, category, description, ideal_customer_profile, pricing_guidance, proof_points_json, active, created_at)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)
             ON CONFLICT (id) DO UPDATE SET name=EXCLUDED.name, description=EXCLUDED.description, ideal_customer_profile=EXCLUDED.ideal_customer_profile, pricing_guidance=EXCLUDED.pricing_guidance, proof_points_json=EXCLUDED.proof_points_json, active=EXCLUDED.active",
        )
        .bind(r.get::<String, _>("id"))
        .bind(r.get::<String, _>("name"))
        .bind(r.get::<String, _>("category"))
        .bind(r.get::<Option<String>, _>("description"))
        .bind(r.get::<Option<String>, _>("ideal_customer_profile"))
        .bind(r.get::<Option<String>, _>("pricing_guidance"))
        .bind(r.get::<Option<String>, _>("proof_points_json"))
        .bind(r.get::<i64, _>("active"))
        .bind(r.get::<String, _>("created_at"))
        .execute(&pg).await;
        crm_rows += 1;
    }

    // 3. companies (chunked in transactions for fast remote sync)
    let co_rows = sqlx::query(
        "SELECT id, name, normalized_name, website, primary_domain, description, industry, country, city, employee_range, company_type, linkedin_url, source_status, lead_score, phone, primary_email, collection_source, business_summary, pain_point, pitch_summary, buyer_reason, created_at, updated_at FROM companies",
    )
    .fetch_all(db.pool())
    .await
    .map_err(|e| DomainError::Storage(e.to_string()))?;
    let mut companies = 0u64;
    for chunk in co_rows.chunks(100) {
        let mut tx = pg.begin().await.map_err(|e| DomainError::Storage(sanitize_pg_error(&e.to_string())))?;
        for r in chunk {
            sqlx::query(
                "INSERT INTO companies (id, name, normalized_name, website, primary_domain, description, industry, country, city, employee_range, company_type, linkedin_url, source_status, lead_score, phone, primary_email, collection_source, business_summary, pain_point, pitch_summary, buyer_reason, created_at, updated_at)
                 VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,$22,$23)
                 ON CONFLICT (id) DO UPDATE SET name=EXCLUDED.name, website=EXCLUDED.website, primary_domain=EXCLUDED.primary_domain, description=EXCLUDED.description, industry=EXCLUDED.industry, country=EXCLUDED.country, city=EXCLUDED.city, employee_range=EXCLUDED.employee_range, source_status=EXCLUDED.source_status, lead_score=EXCLUDED.lead_score, phone=EXCLUDED.phone, primary_email=EXCLUDED.primary_email, business_summary=EXCLUDED.business_summary, pain_point=EXCLUDED.pain_point, pitch_summary=EXCLUDED.pitch_summary, buyer_reason=EXCLUDED.buyer_reason, updated_at=EXCLUDED.updated_at",
            )
            .bind(r.get::<String, _>("id"))
            .bind(r.get::<String, _>("name"))
            .bind(r.get::<String, _>("normalized_name"))
            .bind(r.get::<Option<String>, _>("website"))
            .bind(r.get::<Option<String>, _>("primary_domain"))
            .bind(r.get::<Option<String>, _>("description"))
            .bind(r.get::<Option<String>, _>("industry"))
            .bind(r.get::<Option<String>, _>("country"))
            .bind(r.get::<Option<String>, _>("city"))
            .bind(r.get::<Option<String>, _>("employee_range"))
            .bind(r.get::<Option<String>, _>("company_type"))
            .bind(r.get::<Option<String>, _>("linkedin_url"))
            .bind(r.get::<String, _>("source_status"))
            .bind(r.get::<f64, _>("lead_score"))
            .bind(r.get::<Option<String>, _>("phone"))
            .bind(r.get::<Option<String>, _>("primary_email"))
            .bind(r.get::<Option<String>, _>("collection_source"))
            .bind(r.get::<Option<String>, _>("business_summary"))
            .bind(r.get::<Option<String>, _>("pain_point"))
            .bind(r.get::<Option<String>, _>("pitch_summary"))
            .bind(r.get::<Option<String>, _>("buyer_reason"))
            .bind(r.get::<String, _>("created_at"))
            .bind(r.get::<String, _>("updated_at"))
            .execute(&mut *tx).await.map_err(|e| DomainError::Storage(sanitize_pg_error(&e.to_string())))?;
            companies += 1;
        }
        tx.commit().await.map_err(|e| DomainError::Storage(sanitize_pg_error(&e.to_string())))?;
    }

    // 4. contacts
    let ct_rows = sqlx::query(
        "SELECT id, company_id, first_name, last_name, full_name, job_title, seniority, email, email_status, phone, linkedin_url, country, created_at, updated_at FROM contacts",
    )
    .fetch_all(db.pool()).await.map_err(|e| DomainError::Storage(e.to_string()))?;
    let mut contacts = 0u64;
    for chunk in ct_rows.chunks(150) {
        let mut tx = pg.begin().await.map_err(|e| DomainError::Storage(sanitize_pg_error(&e.to_string())))?;
        for r in chunk {
            sqlx::query(
                "INSERT INTO contacts (id, company_id, first_name, last_name, full_name, job_title, seniority, email, email_status, phone, linkedin_url, country, created_at, updated_at)
                 VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14)
                 ON CONFLICT (id) DO UPDATE SET full_name=EXCLUDED.full_name, job_title=EXCLUDED.job_title, seniority=EXCLUDED.seniority, email=EXCLUDED.email, email_status=EXCLUDED.email_status, phone=EXCLUDED.phone, linkedin_url=EXCLUDED.linkedin_url, country=EXCLUDED.country, updated_at=EXCLUDED.updated_at",
            )
            .bind(r.get::<String, _>("id"))
            .bind(r.get::<String, _>("company_id"))
            .bind(r.get::<Option<String>, _>("first_name"))
            .bind(r.get::<Option<String>, _>("last_name"))
            .bind(r.get::<Option<String>, _>("full_name"))
            .bind(r.get::<Option<String>, _>("job_title"))
            .bind(r.get::<Option<String>, _>("seniority"))
            .bind(r.get::<Option<String>, _>("email"))
            .bind(r.get::<Option<String>, _>("email_status"))
            .bind(r.get::<Option<String>, _>("phone"))
            .bind(r.get::<Option<String>, _>("linkedin_url"))
            .bind(r.get::<Option<String>, _>("country"))
            .bind(r.get::<String, _>("created_at"))
            .bind(r.get::<String, _>("updated_at"))
            .execute(&mut *tx).await.map_err(|e| DomainError::Storage(sanitize_pg_error(&e.to_string())))?;
            contacts += 1;
        }
        tx.commit().await.map_err(|e| DomainError::Storage(sanitize_pg_error(&e.to_string())))?;
    }

    // 5. research_reports
    let rr_rows = sqlx::query(
        "SELECT id, company_id, status, summary, business_model, products_json, technology_json, growth_signals_json, pain_points_json, research_version, created_at, completed_at FROM research_reports",
    )
    .fetch_all(db.pool()).await.unwrap_or_default();
    let mut research_reports = 0u64;
    for chunk in rr_rows.chunks(100) {
        let mut tx = pg.begin().await.map_err(|e| DomainError::Storage(sanitize_pg_error(&e.to_string())))?;
        for r in chunk {
            sqlx::query(
                "INSERT INTO research_reports (id, company_id, status, summary, business_model, products_json, technology_json, growth_signals_json, pain_points_json, research_version, created_at, completed_at)
                 VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)
                 ON CONFLICT (id) DO UPDATE SET status=EXCLUDED.status, summary=EXCLUDED.summary, completed_at=EXCLUDED.completed_at",
            )
            .bind(r.get::<String, _>("id"))
            .bind(r.get::<String, _>("company_id"))
            .bind(r.get::<String, _>("status"))
            .bind(r.get::<Option<String>, _>("summary"))
            .bind(r.get::<Option<String>, _>("business_model"))
            .bind(r.get::<Option<String>, _>("products_json"))
            .bind(r.get::<Option<String>, _>("technology_json"))
            .bind(r.get::<Option<String>, _>("growth_signals_json"))
            .bind(r.get::<Option<String>, _>("pain_points_json"))
            .bind(r.get::<i64, _>("research_version"))
            .bind(r.get::<String, _>("created_at"))
            .bind(r.get::<Option<String>, _>("completed_at"))
            .execute(&mut *tx).await.map_err(|e| DomainError::Storage(sanitize_pg_error(&e.to_string())))?;
            research_reports += 1;
        }
        tx.commit().await.map_err(|e| DomainError::Storage(sanitize_pg_error(&e.to_string())))?;
    }

    // 6. opportunities
    let op_rows = sqlx::query(
        "SELECT id, company_id, service_id, title, problem_hypothesis, proposed_solution, relevance_score, evidence_score, estimated_value, status, created_at, updated_at FROM opportunities",
    )
    .fetch_all(db.pool()).await.unwrap_or_default();
    let mut opportunities = 0u64;
    for chunk in op_rows.chunks(150) {
        let mut tx = pg.begin().await.map_err(|e| DomainError::Storage(sanitize_pg_error(&e.to_string())))?;
        for r in chunk {
            sqlx::query(
                "INSERT INTO opportunities (id, company_id, service_id, title, problem_hypothesis, proposed_solution, relevance_score, evidence_score, estimated_value, status, created_at, updated_at)
                 VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)
                 ON CONFLICT (id) DO UPDATE SET title=EXCLUDED.title, status=EXCLUDED.status, relevance_score=EXCLUDED.relevance_score, evidence_score=EXCLUDED.evidence_score, updated_at=EXCLUDED.updated_at",
            )
            .bind(r.get::<String, _>("id"))
            .bind(r.get::<String, _>("company_id"))
            .bind(r.get::<String, _>("service_id"))
            .bind(r.get::<String, _>("title"))
            .bind(r.get::<Option<String>, _>("problem_hypothesis"))
            .bind(r.get::<Option<String>, _>("proposed_solution"))
            .bind(r.get::<f64, _>("relevance_score"))
            .bind(r.get::<f64, _>("evidence_score"))
            .bind(r.get::<Option<String>, _>("estimated_value"))
            .bind(r.get::<String, _>("status"))
            .bind(r.get::<String, _>("created_at"))
            .bind(r.get::<String, _>("updated_at"))
            .execute(&mut *tx).await.map_err(|e| DomainError::Storage(sanitize_pg_error(&e.to_string())))?;
            opportunities += 1;
        }
        tx.commit().await.map_err(|e| DomainError::Storage(sanitize_pg_error(&e.to_string())))?;
    }

    // 7. email_verifications
    let ev_rows = sqlx::query("SELECT id, contact_id, email, status, provider, checked_at, details_json FROM email_verifications")
        .fetch_all(db.pool()).await.unwrap_or_default();
    let mut email_verifications = 0u64;
    for chunk in ev_rows.chunks(200) {
        let mut tx = pg.begin().await.map_err(|e| DomainError::Storage(sanitize_pg_error(&e.to_string())))?;
        for r in chunk {
            sqlx::query(
                "INSERT INTO email_verifications (id, contact_id, email, status, provider, checked_at, details_json)
                 VALUES ($1,$2,$3,$4,$5,$6,$7) ON CONFLICT (id) DO NOTHING",
            )
            .bind(r.get::<String, _>("id"))
            .bind(r.get::<String, _>("contact_id"))
            .bind(r.get::<String, _>("email"))
            .bind(r.get::<String, _>("status"))
            .bind(r.get::<Option<String>, _>("provider"))
            .bind(r.get::<String, _>("checked_at"))
            .bind(r.get::<Option<String>, _>("details_json"))
            .execute(&mut *tx).await.map_err(|e| DomainError::Storage(sanitize_pg_error(&e.to_string())))?;
            email_verifications += 1;
        }
        tx.commit().await.map_err(|e| DomainError::Storage(sanitize_pg_error(&e.to_string())))?;
    }

    // 8. eligibility_checks
    let ec_rows = sqlx::query("SELECT id, contact_id, campaign_id, result, jurisdiction, legal_basis, reason, checked_at FROM eligibility_checks")
        .fetch_all(db.pool()).await.unwrap_or_default();
    let mut eligibility_checks = 0u64;
    for chunk in ec_rows.chunks(200) {
        let mut tx = pg.begin().await.map_err(|e| DomainError::Storage(sanitize_pg_error(&e.to_string())))?;
        for r in chunk {
            sqlx::query(
                "INSERT INTO eligibility_checks (id, contact_id, campaign_id, result, jurisdiction, legal_basis, reason, checked_at)
                 VALUES ($1,$2,$3,$4,$5,$6,$7,$8) ON CONFLICT (id) DO NOTHING",
            )
            .bind(r.get::<String, _>("id"))
            .bind(r.get::<String, _>("contact_id"))
            .bind(r.get::<Option<String>, _>("campaign_id"))
            .bind(r.get::<String, _>("result"))
            .bind(r.get::<Option<String>, _>("jurisdiction"))
            .bind(r.get::<Option<String>, _>("legal_basis"))
            .bind(r.get::<Option<String>, _>("reason"))
            .bind(r.get::<String, _>("checked_at"))
            .execute(&mut *tx).await.map_err(|e| DomainError::Storage(sanitize_pg_error(&e.to_string())))?;
            eligibility_checks += 1;
        }
        tx.commit().await.map_err(|e| DomainError::Storage(sanitize_pg_error(&e.to_string())))?;
    }

    // 9. consent_records
    let cr_rows = sqlx::query("SELECT id, contact_id, email, jurisdiction, legal_basis, evidence, recorded_at, expires_at FROM consent_records")
        .fetch_all(db.pool()).await.unwrap_or_default();
    let mut consent_records = 0u64;
    for r in &cr_rows {
        let _ = sqlx::query(
            "INSERT INTO consent_records (id, contact_id, email, jurisdiction, legal_basis, evidence, recorded_at, expires_at)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8) ON CONFLICT (id) DO NOTHING",
        )
        .bind(r.get::<String, _>("id"))
        .bind(r.get::<Option<String>, _>("contact_id"))
        .bind(r.get::<String, _>("email"))
        .bind(r.get::<Option<String>, _>("jurisdiction"))
        .bind(r.get::<Option<String>, _>("legal_basis"))
        .bind(r.get::<Option<String>, _>("evidence"))
        .bind(r.get::<String, _>("recorded_at"))
        .bind(r.get::<Option<String>, _>("expires_at"))
        .execute(&pg).await;
        consent_records += 1;
    }

    // 10. suppressions
    let sup_rows = sqlx::query("SELECT id, email_normalized, reason, source, created_at FROM suppressions")
        .fetch_all(db.pool()).await.unwrap_or_default();
    let mut suppressions = 0u64;
    for r in &sup_rows {
        let _ = sqlx::query(
            "INSERT INTO suppressions (id, email_normalized, reason, source, created_at)
             VALUES ($1,$2,$3,$4,$5) ON CONFLICT (email_normalized) DO UPDATE SET reason=EXCLUDED.reason",
        )
        .bind(r.get::<String, _>("id"))
        .bind(r.get::<String, _>("email_normalized"))
        .bind(r.get::<String, _>("reason"))
        .bind(r.get::<Option<String>, _>("source"))
        .bind(r.get::<String, _>("created_at"))
        .execute(&pg).await;
        suppressions += 1;
    }

    // 11. campaigns, deals, tasks, notes, meetings
    let camp_rows = sqlx::query("SELECT id, name, status, service_id, sender_account_id, target_country, target_industry, settings_json, created_at, updated_at FROM campaigns")
        .fetch_all(db.pool()).await.unwrap_or_default();
    for r in &camp_rows {
        let _ = sqlx::query(
            "INSERT INTO campaigns (id, name, status, service_id, sender_account_id, target_country, target_industry, settings_json, created_at, updated_at)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10) ON CONFLICT (id) DO UPDATE SET status=EXCLUDED.status, updated_at=EXCLUDED.updated_at",
        )
        .bind(r.get::<String, _>("id"))
        .bind(r.get::<String, _>("name"))
        .bind(r.get::<String, _>("status"))
        .bind(r.get::<Option<String>, _>("service_id"))
        .bind(r.get::<Option<String>, _>("sender_account_id"))
        .bind(r.get::<Option<String>, _>("target_country"))
        .bind(r.get::<Option<String>, _>("target_industry"))
        .bind(r.get::<Option<String>, _>("settings_json"))
        .bind(r.get::<String, _>("created_at"))
        .bind(r.get::<String, _>("updated_at"))
        .execute(&pg).await;
        crm_rows += 1;
    }

    let deal_rows = sqlx::query("SELECT id, company_id, contact_id, opportunity_id, title, stage, value_usd, probability, expected_close_date, created_at, updated_at FROM deals")
        .fetch_all(db.pool()).await.unwrap_or_default();
    for r in &deal_rows {
        let _ = sqlx::query(
            "INSERT INTO deals (id, company_id, contact_id, opportunity_id, title, stage, value_usd, probability, expected_close_date, created_at, updated_at)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11) ON CONFLICT (id) DO UPDATE SET stage=EXCLUDED.stage, value_usd=EXCLUDED.value_usd, updated_at=EXCLUDED.updated_at",
        )
        .bind(r.get::<String, _>("id"))
        .bind(r.get::<String, _>("company_id"))
        .bind(r.get::<Option<String>, _>("contact_id"))
        .bind(r.get::<Option<String>, _>("opportunity_id"))
        .bind(r.get::<String, _>("title"))
        .bind(r.get::<String, _>("stage"))
        .bind(r.get::<Option<f64>, _>("value_usd"))
        .bind(r.get::<Option<f64>, _>("probability"))
        .bind(r.get::<Option<String>, _>("expected_close_date"))
        .bind(r.get::<String, _>("created_at"))
        .bind(r.get::<String, _>("updated_at"))
        .execute(&pg).await;
        crm_rows += 1;
    }

    let task_rows = sqlx::query("SELECT id, title, description, entity_type, entity_id, due_at, status, priority, created_at FROM tasks")
        .fetch_all(db.pool()).await.unwrap_or_default();
    for r in &task_rows {
        let _ = sqlx::query(
            "INSERT INTO tasks (id, title, description, entity_type, entity_id, due_at, status, priority, created_at)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9) ON CONFLICT (id) DO UPDATE SET status=EXCLUDED.status",
        )
        .bind(r.get::<String, _>("id"))
        .bind(r.get::<String, _>("title"))
        .bind(r.get::<Option<String>, _>("description"))
        .bind(r.get::<Option<String>, _>("entity_type"))
        .bind(r.get::<Option<String>, _>("entity_id"))
        .bind(r.get::<Option<String>, _>("due_at"))
        .bind(r.get::<String, _>("status"))
        .bind(r.get::<i64, _>("priority"))
        .bind(r.get::<String, _>("created_at"))
        .execute(&pg).await;
        crm_rows += 1;
    }

    let note_rows = sqlx::query("SELECT id, entity_type, entity_id, content, created_at FROM notes")
        .fetch_all(db.pool()).await.unwrap_or_default();
    for r in &note_rows {
        let _ = sqlx::query(
            "INSERT INTO notes (id, entity_type, entity_id, content, created_at)
             VALUES ($1,$2,$3,$4,$5) ON CONFLICT (id) DO NOTHING",
        )
        .bind(r.get::<String, _>("id"))
        .bind(r.get::<String, _>("entity_type"))
        .bind(r.get::<String, _>("entity_id"))
        .bind(r.get::<String, _>("content"))
        .bind(r.get::<String, _>("created_at"))
        .execute(&pg).await;
        crm_rows += 1;
    }

    let mt_rows = sqlx::query("SELECT id, deal_id, contact_id, title, scheduled_at, duration_minutes, meeting_url, status, notes, created_at FROM meetings")
        .fetch_all(db.pool()).await.unwrap_or_default();
    for r in &mt_rows {
        let _ = sqlx::query(
            "INSERT INTO meetings (id, deal_id, contact_id, title, scheduled_at, duration_minutes, meeting_url, status, notes, created_at)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10) ON CONFLICT (id) DO UPDATE SET status=EXCLUDED.status, scheduled_at=EXCLUDED.scheduled_at",
        )
        .bind(r.get::<String, _>("id"))
        .bind(r.get::<Option<String>, _>("deal_id"))
        .bind(r.get::<Option<String>, _>("contact_id"))
        .bind(r.get::<String, _>("title"))
        .bind(r.get::<String, _>("scheduled_at"))
        .bind(r.get::<Option<i64>, _>("duration_minutes"))
        .bind(r.get::<Option<String>, _>("meeting_url"))
        .bind(r.get::<String, _>("status"))
        .bind(r.get::<Option<String>, _>("notes"))
        .bind(r.get::<String, _>("created_at"))
        .execute(&pg).await;
        crm_rows += 1;
    }

    pg.close().await;
    let total_rows = companies
        + contacts
        + opportunities
        + research_reports
        + email_verifications
        + eligibility_checks
        + consent_records
        + suppressions
        + crm_rows;

    Ok(PostgresSyncResult {
        companies,
        contacts,
        opportunities,
        research_reports,
        email_verifications,
        eligibility_checks,
        consent_records,
        suppressions,
        crm_rows,
        total_rows,
        synced_at: now_iso(),
    })
}

/// Restores any missing companies, contacts, suppressions & consent records from Postgres into local SQLite.
pub async fn run_postgres_restore_missing(db: &Database, pg_url: &str) -> DomainResult<PostgresSyncResult> {
    let pg = connect_pg(pg_url).await?;
    ensure_mirror_schema(&pg).await?;

    let mut companies = 0u64;
    let co_rows = sqlx::query(
        "SELECT id, name, normalized_name, website, primary_domain, description, industry, country, city, employee_range, company_type, linkedin_url, source_status, lead_score, phone, primary_email, collection_source, business_summary, pain_point, pitch_summary, buyer_reason, created_at, updated_at FROM companies",
    )
    .fetch_all(&pg).await.unwrap_or_default();
    for r in &co_rows {
        let res = sqlx::query(
            "INSERT OR IGNORE INTO companies (id, name, normalized_name, website, primary_domain, description, industry, country, city, employee_range, company_type, linkedin_url, source_status, lead_score, phone, primary_email, collection_source, business_summary, pain_point, pitch_summary, buyer_reason, created_at, updated_at)
             VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
        )
        .bind(r.get::<String, _>("id"))
        .bind(r.get::<String, _>("name"))
        .bind(r.get::<String, _>("normalized_name"))
        .bind(r.get::<Option<String>, _>("website"))
        .bind(r.get::<Option<String>, _>("primary_domain"))
        .bind(r.get::<Option<String>, _>("description"))
        .bind(r.get::<Option<String>, _>("industry"))
        .bind(r.get::<Option<String>, _>("country"))
        .bind(r.get::<Option<String>, _>("city"))
        .bind(r.get::<Option<String>, _>("employee_range"))
        .bind(r.get::<Option<String>, _>("company_type"))
        .bind(r.get::<Option<String>, _>("linkedin_url"))
        .bind(r.get::<String, _>("source_status"))
        .bind(r.get::<f64, _>("lead_score"))
        .bind(r.get::<Option<String>, _>("phone"))
        .bind(r.get::<Option<String>, _>("primary_email"))
        .bind(r.get::<Option<String>, _>("collection_source"))
        .bind(r.get::<Option<String>, _>("business_summary"))
        .bind(r.get::<Option<String>, _>("pain_point"))
        .bind(r.get::<Option<String>, _>("pitch_summary"))
        .bind(r.get::<Option<String>, _>("buyer_reason"))
        .bind(r.get::<String, _>("created_at"))
        .bind(r.get::<String, _>("updated_at"))
        .execute(db.pool()).await;
        if let Ok(done) = res {
            companies += done.rows_affected();
        }
    }

    let mut contacts = 0u64;
    let ct_rows = sqlx::query(
        "SELECT id, company_id, first_name, last_name, full_name, job_title, seniority, email, email_status, phone, linkedin_url, country, created_at, updated_at FROM contacts",
    )
    .fetch_all(&pg).await.unwrap_or_default();
    for r in &ct_rows {
        let res = sqlx::query(
            "INSERT OR IGNORE INTO contacts (id, company_id, first_name, last_name, full_name, job_title, seniority, email, email_status, phone, linkedin_url, country, created_at, updated_at)
             VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
        )
        .bind(r.get::<String, _>("id"))
        .bind(r.get::<String, _>("company_id"))
        .bind(r.get::<Option<String>, _>("first_name"))
        .bind(r.get::<Option<String>, _>("last_name"))
        .bind(r.get::<Option<String>, _>("full_name"))
        .bind(r.get::<Option<String>, _>("job_title"))
        .bind(r.get::<Option<String>, _>("seniority"))
        .bind(r.get::<Option<String>, _>("email"))
        .bind(r.get::<Option<String>, _>("email_status"))
        .bind(r.get::<Option<String>, _>("phone"))
        .bind(r.get::<Option<String>, _>("linkedin_url"))
        .bind(r.get::<Option<String>, _>("country"))
        .bind(r.get::<String, _>("created_at"))
        .bind(r.get::<String, _>("updated_at"))
        .execute(db.pool()).await;
        if let Ok(done) = res {
            contacts += done.rows_affected();
        }
    }

    let mut suppressions = 0u64;
    let sup_rows = sqlx::query("SELECT id, email_normalized, reason, source, created_at FROM suppressions")
        .fetch_all(&pg).await.unwrap_or_default();
    for r in &sup_rows {
        let res = sqlx::query("INSERT OR IGNORE INTO suppressions (id, email_normalized, reason, source, created_at) VALUES (?,?,?,?,?)")
            .bind(r.get::<String, _>("id"))
            .bind(r.get::<String, _>("email_normalized"))
            .bind(r.get::<String, _>("reason"))
            .bind(r.get::<Option<String>, _>("source"))
            .bind(r.get::<String, _>("created_at"))
            .execute(db.pool()).await;
        if let Ok(done) = res {
            suppressions += done.rows_affected();
        }
    }

    pg.close().await;
    let total_rows = companies + contacts + suppressions;
    Ok(PostgresSyncResult {
        companies,
        contacts,
        opportunities: 0,
        research_reports: 0,
        email_verifications: 0,
        eligibility_checks: 0,
        consent_records: 0,
        suppressions,
        crm_rows: 0,
        total_rows,
        synced_at: now_iso(),
    })
}

/// Background periodic sync helper invoked safely from the app scheduler (every 15 minutes).
pub async fn maybe_run_periodic_postgres_sync(db: &Database, secrets: &Arc<dyn SecretStore>) {
    let agency = database::AgencyRepo::new(db.clone());
    let mut meta: PostgresSyncMeta = agency
        .get_setting(SETTINGS_KEY)
        .await
        .ok()
        .flatten()
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default();
    if !meta.auto_sync_enabled {
        return;
    }
    let Some(pg_url) = get_secret_nonblocking(secrets, KC_POSTGRES_URL)
        .await
        .filter(|s| s.starts_with("postgres://") || s.starts_with("postgresql://"))
    else {
        return;
    };
    match run_sqlite_to_postgres_sync(db, &pg_url).await {
        Ok(res) => {
            meta.last_sync_at = Some(res.synced_at.clone());
            meta.last_error = None;
            meta.companies_synced = res.companies;
            meta.contacts_synced = res.contacts;
            meta.opportunities_synced = res.opportunities;
            meta.total_rows_synced = res.total_rows;
            let _ = agency
                .set_setting(SETTINGS_KEY, serde_json::to_value(&meta).unwrap_or_default())
                .await;
            let _ = db
                .log_audit(
                    "postgres_sync_completed",
                    Some("backup"),
                    None,
                    Some(json!({ "companies": res.companies, "contacts": res.contacts, "total_rows": res.total_rows })),
                )
                .await;
        }
        Err(e) => {
            let clean = sanitize_pg_error(&e.to_string());
            tracing::warn!(error = %clean, "periodic postgres sync failed");
            meta.last_error = Some(clean);
            let _ = agency
                .set_setting(SETTINGS_KEY, serde_json::to_value(&meta).unwrap_or_default())
                .await;
        }
    }
}

impl AppServices {
    async fn load_pg_meta(&self) -> PostgresSyncMeta {
        self.agency_repo
            .get_setting(SETTINGS_KEY)
            .await
            .ok()
            .flatten()
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default()
    }

    pub async fn get_postgres_sync_status(&self) -> DomainResult<PostgresSyncStatus> {
        let meta = self.load_pg_meta().await;
        let url = get_secret_nonblocking(&self.secrets, KC_POSTGRES_URL).await;
        let configured = url
            .as_deref()
            .map(|s| s.starts_with("postgres://") || s.starts_with("postgresql://"))
            .unwrap_or(false);
        let host_preview = url.as_deref().and_then(host_preview_from_url);
        Ok(PostgresSyncStatus {
            configured,
            auto_sync_enabled: meta.auto_sync_enabled,
            host_preview,
            last_sync_at: meta.last_sync_at,
            last_error: meta.last_error,
            companies_synced: meta.companies_synced,
            contacts_synced: meta.contacts_synced,
            opportunities_synced: meta.opportunities_synced,
            total_rows_synced: meta.total_rows_synced,
        })
    }

    pub async fn save_postgres_sync_config(
        &self,
        postgres_url: Option<String>,
        auto_sync_enabled: Option<bool>,
    ) -> DomainResult<PostgresSyncStatus> {
        let mut meta = self.load_pg_meta().await;
        if let Some(raw_url) = postgres_url.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
            if !(raw_url.starts_with("postgres://") || raw_url.starts_with("postgresql://")) {
                return Err(DomainError::Validation(
                    "Postgres URL must start with postgres:// or postgresql://".into(),
                ));
            }
            self.secrets.set_secret(KC_POSTGRES_URL, &raw_url)?;
        }
        if let Some(enabled) = auto_sync_enabled {
            meta.auto_sync_enabled = enabled;
        }
        self.agency_repo
            .set_setting(SETTINGS_KEY, serde_json::to_value(&meta).unwrap_or_default())
            .await?;
        self.get_postgres_sync_status().await
    }

    pub async fn sync_to_postgres_now(&self) -> DomainResult<PostgresSyncResult> {
        let url = get_secret_nonblocking(&self.secrets, KC_POSTGRES_URL)
            .await
            .filter(|s| s.starts_with("postgres://") || s.starts_with("postgresql://"))
            .ok_or_else(|| DomainError::Validation("Postgres backup URL not configured in Keychain".into()))?;
        let mut meta = self.load_pg_meta().await;
        match run_sqlite_to_postgres_sync(&self.db, &url).await {
            Ok(res) => {
                meta.last_sync_at = Some(res.synced_at.clone());
                meta.last_error = None;
                meta.companies_synced = res.companies;
                meta.contacts_synced = res.contacts;
                meta.opportunities_synced = res.opportunities;
                meta.total_rows_synced = res.total_rows;
                let _ = self
                    .agency_repo
                    .set_setting(SETTINGS_KEY, serde_json::to_value(&meta).unwrap_or_default())
                    .await;
                Ok(res)
            }
            Err(e) => {
                let clean = sanitize_pg_error(&e.to_string());
                meta.last_error = Some(clean.clone());
                let _ = self
                    .agency_repo
                    .set_setting(SETTINGS_KEY, serde_json::to_value(&meta).unwrap_or_default())
                    .await;
                Err(DomainError::Storage(clean))
            }
        }
    }

    pub async fn restore_from_postgres_now(&self) -> DomainResult<PostgresSyncResult> {
        let url = get_secret_nonblocking(&self.secrets, KC_POSTGRES_URL)
            .await
            .filter(|s| s.starts_with("postgres://") || s.starts_with("postgresql://"))
            .ok_or_else(|| DomainError::Validation("Postgres backup URL not configured in Keychain".into()))?;
        run_postgres_restore_missing(&self.db, &url).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_credentials_from_postgres_error_messages() {
        let raw = "connect failed to postgres://user123:supersecret@db.prisma.io:5432/postgres?sslmode=require";
        let clean = sanitize_pg_error(raw);
        assert!(!clean.contains("supersecret"));
        assert!(!clean.contains("user123"));
        assert!(clean.contains("db.prisma.io:5432"));
    }
}

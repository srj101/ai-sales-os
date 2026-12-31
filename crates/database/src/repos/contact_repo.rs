use crate::{map_sqlx_err, Database};
use domain::{new_id, now_iso, Contact, DomainError, DomainResult, EmailVerificationRecord};
use serde::{Deserialize, Serialize};
use sqlx::Row;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CuratedLead {
    pub contact_id: String,
    pub company_id: String,
    pub company_name: String,
    pub company_domain: Option<String>,
    pub company_score: f64,
    pub company_status: String,
    pub industry: Option<String>,
    pub city: Option<String>,
    pub country: Option<String>,
    pub employee_range: Option<String>,
    pub collection_source: Option<String>,
    pub pain_point: Option<String>,
    pub pitch_summary: Option<String>,
    pub full_name: Option<String>,
    pub job_title: Option<String>,
    pub seniority: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub linkedin_url: Option<String>,
    pub email_status: String,
    pub bounce_risk: Option<String>,
    pub is_role_based: bool,
    pub catch_all: bool,
    pub eligibility_result: Option<String>,
    pub jurisdiction: Option<String>,
    pub legal_basis: Option<String>,
    pub eligibility_reason: Option<String>,
    pub is_suppressed: bool,
    /// `"green"` (ready to email), `"yellow"` (verifying / review / basis needed), `"linkedin"` (LinkedIn decision-maker without email yet), `"red"` (suppressed / invalid / low fit)
    pub signal: String,
    pub readiness_label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnrichmentTarget {
    pub company_id: String,
    pub company_name: String,
    pub primary_domain: String,
    pub country: Option<String>,
    pub attempt_number: i64,
    pub pain_point: Option<String>,
    pub pitch_summary: Option<String>,
}

#[derive(Clone)]
pub struct ContactRepo {
    db: Database,
}

impl ContactRepo {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub async fn create(&self, contact: &Contact) -> DomainResult<Contact> {
        sqlx::query(
            "INSERT INTO contacts (
                id, company_id, first_name, last_name, full_name, job_title, seniority,
                email, email_status, phone, linkedin_url, country, created_at, updated_at
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&contact.id)
        .bind(&contact.company_id)
        .bind(&contact.first_name)
        .bind(&contact.last_name)
        .bind(&contact.full_name)
        .bind(&contact.job_title)
        .bind(&contact.seniority)
        .bind(&contact.email)
        .bind(&contact.email_status)
        .bind(&contact.phone)
        .bind(&contact.linkedin_url)
        .bind(&contact.country)
        .bind(&contact.created_at)
        .bind(&contact.updated_at)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        self.get(&contact.id).await
    }

    pub async fn get(&self, id: &str) -> DomainResult<Contact> {
        let row = sqlx::query("SELECT * FROM contacts WHERE id = ?")
            .bind(id)
            .fetch_optional(self.db.pool())
            .await
            .map_err(map_sqlx_err)?
            .ok_or_else(|| DomainError::NotFound {
                entity: "contact".into(),
                id: id.into(),
            })?;
        Ok(row_to_contact(&row))
    }

    pub async fn list(&self, company_id: Option<&str>, limit: i64) -> DomainResult<Vec<Contact>> {
        let rows = if let Some(cid) = company_id {
            sqlx::query(
                "SELECT * FROM contacts WHERE company_id = ? ORDER BY updated_at DESC LIMIT ?",
            )
            .bind(cid)
            .bind(limit)
            .fetch_all(self.db.pool())
            .await
            .map_err(map_sqlx_err)?
        } else {
            sqlx::query("SELECT * FROM contacts ORDER BY updated_at DESC LIMIT ?")
                .bind(limit)
                .fetch_all(self.db.pool())
                .await
                .map_err(map_sqlx_err)?
        };
        Ok(rows.iter().map(row_to_contact).collect())
    }

    pub async fn record_verification(
        &self,
        contact_id: &str,
        email: &str,
        status: &str,
        provider: &str,
        details_json: Option<String>,
    ) -> DomainResult<EmailVerificationRecord> {
        let id = new_id();
        let now = now_iso();
        sqlx::query(
            "INSERT INTO email_verifications (id, contact_id, email, status, provider, checked_at, details_json)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&id)
        .bind(contact_id)
        .bind(email)
        .bind(status)
        .bind(provider)
        .bind(&now)
        .bind(&details_json)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        sqlx::query("UPDATE contacts SET email = ?, email_status = ?, updated_at = ? WHERE id = ?")
            .bind(email)
            .bind(status)
            .bind(&now)
            .bind(contact_id)
            .execute(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        Ok(EmailVerificationRecord {
            id,
            contact_id: contact_id.into(),
            email: email.into(),
            status: status.into(),
            provider: Some(provider.into()),
            checked_at: now,
            details_json,
        })
    }

    pub async fn attach_email_if_missing(
        &self,
        contact_id: &str,
        email: &str,
    ) -> DomainResult<()> {
        let now = now_iso();
        sqlx::query(
            "UPDATE contacts SET email = ?, email_status = 'unverified', updated_at = ?
             WHERE id = ? AND (email IS NULL OR TRIM(email) = '')",
        )
        .bind(email)
        .bind(&now)
        .bind(contact_id)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn update_contact_missing_details(
        &self,
        contact_id: &str,
        job_title: Option<&str>,
        phone: Option<&str>,
    ) -> DomainResult<()> {
        let now = now_iso();
        if let Some(title) = job_title.map(str::trim).filter(|s| !s.is_empty()) {
            sqlx::query(
                "UPDATE contacts SET job_title = ?, updated_at = ?
                 WHERE id = ? AND (job_title IS NULL OR TRIM(job_title) = '' OR LOWER(job_title) LIKE '%public executive email%')",
            )
            .bind(title)
            .bind(&now)
            .bind(contact_id)
            .execute(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        }
        if let Some(ph) = phone.map(str::trim).filter(|s| !s.is_empty()) {
            sqlx::query(
                "UPDATE contacts SET phone = ?, updated_at = ?
                 WHERE id = ? AND (phone IS NULL OR TRIM(phone) = '')",
            )
            .bind(ph)
            .bind(&now)
            .bind(contact_id)
            .execute(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        }
        Ok(())
    }

    pub async fn update_company_missing_details(
        &self,
        company_id: &str,
        phone: Option<&str>,
        pain_point: Option<&str>,
        pitch_summary: Option<&str>,
    ) -> DomainResult<()> {
        let now = now_iso();
        if let Some(ph) = phone.map(str::trim).filter(|s| !s.is_empty()) {
            sqlx::query(
                "UPDATE companies SET phone = ?, updated_at = ?
                 WHERE id = ? AND (phone IS NULL OR TRIM(phone) = '')",
            )
            .bind(ph)
            .bind(&now)
            .bind(company_id)
            .execute(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        }
        if let Some(pp) = pain_point.map(str::trim).filter(|s| s.len() >= 12) {
            sqlx::query(
                "UPDATE companies SET pain_point = ?, updated_at = ?
                 WHERE id = ? AND (pain_point IS NULL OR TRIM(pain_point) = '')",
            )
            .bind(pp)
            .bind(&now)
            .bind(company_id)
            .execute(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        }
        if let Some(ps) = pitch_summary.map(str::trim).filter(|s| s.len() >= 12) {
            sqlx::query(
                "UPDATE companies SET pitch_summary = ?, updated_at = ?
                 WHERE id = ? AND (pitch_summary IS NULL OR TRIM(pitch_summary) = '')",
            )
            .bind(ps)
            .bind(&now)
            .bind(company_id)
            .execute(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        }
        Ok(())
    }

    /// Selects LinkedIn-only, Review (generic/catch-all/unverified), and Blocked (invalid/bounced)
    /// companies for the multi-attempt Background AI Enrichment Agent.
    /// Spaces retries: attempt 1 immediate, attempt 2 after 6h, attempt 3 after 24h (max 3 attempts).
    pub async fn list_enrichment_agent_targets(
        &self,
        limit: i64,
    ) -> DomainResult<Vec<EnrichmentTarget>> {
        let rows = sqlx::query(
            "SELECT
                co.id AS company_id,
                co.name AS company_name,
                co.primary_domain AS primary_domain,
                co.country AS country,
                co.pain_point AS pain_point,
                co.pitch_summary AS pitch_summary,
                (
                    SELECT COUNT(*) FROM audit_logs a
                    WHERE a.action = 'ai_enrichment_agent_ran' AND a.entity_id = co.id
                ) AS prev_attempts,
                (
                    SELECT MAX(a.created_at) FROM audit_logs a
                    WHERE a.action = 'ai_enrichment_agent_ran' AND a.entity_id = co.id
                ) AS last_attempt_at
             FROM companies co
             WHERE co.primary_domain IS NOT NULL AND TRIM(co.primary_domain) != ''
               AND co.source_status != 'low_fit'
               AND EXISTS (
                   SELECT 1 FROM contacts ct
                   WHERE ct.company_id = co.id
                     AND NOT EXISTS (
                         SELECT 1 FROM suppressions s
                         WHERE s.email_normalized = LOWER(TRIM(COALESCE(ct.email, '')))
                     )
                     AND (
                         (ct.email IS NULL OR TRIM(ct.email) = '')
                         OR ct.email_status IN ('invalid', 'disposable', 'risky_catch_all', 'unverified')
                         OR LOWER(ct.email) LIKE 'info@%'
                         OR LOWER(ct.email) LIKE 'contact@%'
                         OR LOWER(ct.email) LIKE 'hello@%'
                         OR LOWER(ct.email) LIKE 'sales@%'
                         OR LOWER(ct.email) LIKE 'support@%'
                     )
               )
             ORDER BY prev_attempts ASC, co.lead_score DESC
             LIMIT ?",
        )
        .bind(limit * 8)
        .fetch_all(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;

        let now = chrono::Utc::now();
        let mut out = Vec::new();
        for r in &rows {
            let prev: i64 = r.get("prev_attempts");
            if prev >= 3 {
                continue;
            }
            let last_at: Option<String> = r.get("last_attempt_at");
            if let Some(ref ts) = last_at {
                if let Ok(parsed) = chrono::DateTime::parse_from_rfc3339(ts) {
                    let wait_hours = if prev == 1 { 6 } else { 24 };
                    if (now - parsed.with_timezone(&chrono::Utc)).num_hours() < wait_hours {
                        continue;
                    }
                }
            }
            out.push(EnrichmentTarget {
                company_id: r.get("company_id"),
                company_name: r.get("company_name"),
                primary_domain: r.get("primary_domain"),
                country: r.get("country"),
                attempt_number: prev + 1,
                pain_point: r.get("pain_point"),
                pitch_summary: r.get("pitch_summary"),
            });
            if out.len() as i64 >= limit {
                break;
            }
        }
        Ok(out)
    }

    pub async fn list_companies_needing_email_boost(
        &self,
        limit: i64,
    ) -> DomainResult<Vec<(String, String, Option<String>)>> {
        let rows = sqlx::query(
            "SELECT co.id, co.primary_domain, co.country
             FROM companies co
             WHERE co.primary_domain IS NOT NULL
               AND co.source_status = 'researched'
               AND NOT EXISTS (
                   SELECT 1 FROM contacts ct
                   WHERE ct.company_id = co.id
                     AND ct.email IS NOT NULL AND TRIM(ct.email) != ''
                     AND LOWER(ct.email) NOT LIKE 'info@%'
                     AND LOWER(ct.email) NOT LIKE 'contact@%'
                     AND LOWER(ct.email) NOT LIKE 'hello@%'
                     AND LOWER(ct.email) NOT LIKE 'sales@%'
                     AND LOWER(ct.email) NOT LIKE 'support@%'
               )
               AND NOT EXISTS (
                   SELECT 1 FROM audit_logs a WHERE a.action = 'email_boost_ran' AND a.entity_id = co.id
               )
             ORDER BY co.lead_score DESC
             LIMIT ?",
        )
        .bind(limit)
        .fetch_all(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(rows
            .iter()
            .map(|r| (r.get("id"), r.get("primary_domain"), r.get("country")))
            .collect())
    }

    pub async fn list_unverified_with_email(&self, limit: i64) -> DomainResult<Vec<Contact>> {
        let rows = sqlx::query(
            "SELECT * FROM contacts
             WHERE email IS NOT NULL AND TRIM(email) != ''
               AND (email_status IS NULL OR email_status = 'unverified')
             ORDER BY updated_at DESC LIMIT ?",
        )
        .bind(limit)
        .fetch_all(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(rows.iter().map(row_to_contact).collect())
    }

    pub async fn list_verified_without_eligibility(&self, limit: i64) -> DomainResult<Vec<Contact>> {
        let rows = sqlx::query(
            "SELECT c.* FROM contacts c
             WHERE c.email IS NOT NULL AND TRIM(c.email) != ''
               AND c.email_status IS NOT NULL AND c.email_status != 'unverified'
               AND NOT EXISTS (
                   SELECT 1 FROM eligibility_checks e WHERE e.contact_id = c.id
               )
             ORDER BY c.updated_at DESC LIMIT ?",
        )
        .bind(limit)
        .fetch_all(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(rows.iter().map(row_to_contact).collect())
    }

    /// Returns a curated, background-verified & compliance-evaluated lead list with green/yellow/red signals.
    pub async fn list_curated_leads(&self, limit: i64) -> DomainResult<Vec<CuratedLead>> {
        let rows = sqlx::query(
            "WITH ranked_ev AS (
                SELECT contact_id, details_json,
                       ROW_NUMBER() OVER (PARTITION BY contact_id ORDER BY checked_at DESC) AS rn
                FROM email_verifications
            ),
            ranked_ec AS (
                SELECT contact_id, result, jurisdiction, legal_basis, reason,
                       ROW_NUMBER() OVER (PARTITION BY contact_id ORDER BY checked_at DESC) AS rn
                FROM eligibility_checks
            ),
            ranked_al AS (
                SELECT entity_id, json_extract(details_json, '$.verdict') AS verdict,
                       ROW_NUMBER() OVER (PARTITION BY entity_id ORDER BY created_at DESC) AS rn
                FROM audit_logs
                WHERE action = 'ai_review_triage'
            )
            SELECT
                ct.id AS contact_id,
                ct.company_id AS company_id,
                co.name AS company_name,
                co.primary_domain AS company_domain,
                co.lead_score AS company_score,
                co.source_status AS company_status,
                co.industry AS industry,
                co.city AS city,
                COALESCE(ct.country, co.country) AS country,
                co.employee_range AS employee_range,
                co.collection_source AS collection_source,
                co.pain_point AS pain_point,
                co.pitch_summary AS pitch_summary,
                ct.full_name AS full_name,
                ct.job_title AS job_title,
                ct.seniority AS seniority,
                ct.email AS email,
                COALESCE(ct.phone, co.phone) AS phone,
                ct.linkedin_url AS linkedin_url,
                COALESCE(ct.email_status, 'unverified') AS email_status,
                ev.details_json AS v_details_json,
                al.verdict AS ai_triage_verdict,
                ec.result AS eligibility_result,
                ec.jurisdiction AS jurisdiction,
                ec.legal_basis AS legal_basis,
                ec.reason AS eligibility_reason,
                EXISTS (
                    SELECT 1 FROM suppressions s
                    WHERE s.email_normalized = LOWER(TRIM(COALESCE(ct.email, '')))
                ) AS is_suppressed
             FROM contacts ct
             JOIN companies co ON co.id = ct.company_id
             LEFT JOIN ranked_ev ev ON ev.contact_id = ct.id AND ev.rn = 1
             LEFT JOIN ranked_ec ec ON ec.contact_id = ct.id AND ec.rn = 1
             LEFT JOIN ranked_al al ON al.entity_id = ct.id AND al.rn = 1
             WHERE (ct.email IS NOT NULL AND TRIM(ct.email) != '')
                OR (ct.linkedin_url IS NOT NULL AND TRIM(ct.linkedin_url) != '')
             ORDER BY
                CASE
                    WHEN ct.email IS NOT NULL AND TRIM(ct.email) != '' AND ct.email_status IN ('verified', 'valid') THEN 0
                    WHEN ct.email IS NOT NULL AND TRIM(ct.email) != '' THEN 1
                    ELSE 2
                END ASC,
                co.lead_score DESC,
                CASE ct.seniority
                    WHEN 'c_level' THEN 0
                    WHEN 'vp' THEN 1
                    WHEN 'director' THEN 2
                    WHEN 'manager' THEN 3
                    WHEN 'individual' THEN 4
                    ELSE 5
                END ASC,
                ct.updated_at DESC
             LIMIT ?",
        )
        .bind(limit)
        .fetch_all(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;

        let mut out = Vec::with_capacity(rows.len());
        for r in &rows {
            let email_status: String = r.get("email_status");
            let v_details_raw: Option<String> = r.get("v_details_json");
            let v_details = v_details_raw
                .as_deref()
                .and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok());
            let bounce_risk = v_details
                .as_ref()
                .and_then(|d| d["bounce_risk"].as_str().map(str::to_string));
            let email_val: Option<String> = r.get("email");
            let local_lc = email_val
                .as_deref()
                .and_then(|e| e.split('@').next())
                .map(|s| s.trim().to_ascii_lowercase())
                .unwrap_or_default();
            let base_local = local_lc.split(['+', '-']).next().unwrap_or(&local_lc);
            let is_known_role_prefix = matches!(
                base_local,
                "info" | "contact" | "contacts" | "hello" | "hi" | "hey" | "office" | "admin"
                | "support" | "help" | "sales" | "enquiries" | "enquiry" | "inquiries"
                | "inquiry" | "team" | "careers" | "jobs" | "hr" | "recruiting"
                | "billing" | "accounts" | "finance" | "press" | "media" | "pr"
                | "legal" | "privacy" | "security" | "compliance" | "abuse"
                | "webmaster" | "postmaster" | "marketing" | "partners" | "partnership"
                | "general" | "mail" | "service" | "reception" | "bookings" | "booking"
                | "orders" | "feedback" | "newsletter" | "noreply" | "no-reply"
                | "donotreply" | "virtualevents" | "events"
            );
            let is_role_based = is_known_role_prefix
                || v_details
                    .as_ref()
                    .and_then(|d| d["is_role_based"].as_bool())
                    .unwrap_or(false)
                || r.get::<Option<String>, _>("job_title")
                    .map(|t| t.to_ascii_lowercase().contains("generic"))
                    .unwrap_or(false);
            let catch_all = v_details
                .as_ref()
                .and_then(|d| d["catch_all"].as_bool())
                .unwrap_or(false);
            let is_suppressed = r.get::<i64, _>("is_suppressed") != 0;
            let eligibility_result: Option<String> = r.get("eligibility_result");
            let jurisdiction: Option<String> = r.get("jurisdiction");
            let company_status: String = r.get("company_status");
            let ai_triage_verdict: Option<String> = r.get("ai_triage_verdict");

            let has_email = email_val
                .as_deref()
                .map(|e| !e.trim().is_empty())
                .unwrap_or(false);
            let linkedin_val: Option<String> = r.get("linkedin_url");
            let has_linkedin = linkedin_val
                .as_deref()
                .map(|u| !u.trim().is_empty())
                .unwrap_or(false);

            let (signal, readiness_label) = if !has_email && has_linkedin {
                ("linkedin", "LinkedIn ready — email lookup active".to_string())
            } else if is_suppressed {
                ("red", "Suppressed — do not send".to_string())
            } else if matches!(email_status.as_str(), "invalid" | "disposable")
                || bounce_risk.as_deref() == Some("certain_bounce")
            {
                ("red", "High bounce / invalid email".to_string())
            } else if company_status == "low_fit" {
                ("red", "AI marked low buyer fit".to_string())
            } else if ai_triage_verdict.as_deref() == Some("JUNK") {
                ("red", "AI flagged mismatch / junk inbox".to_string())
            } else if ai_triage_verdict.as_deref() == Some("PROMOTE")
                && !is_role_based
                && (email_status == "risky_catch_all" || catch_all)
            {
                ("green", "Ready — AI-approved direct catch-all (medium bounce risk)".to_string())
            } else if email_status == "unverified" {
                ("yellow", "Auto-verifying in background".to_string())
            } else if email_status == "risky_catch_all" || catch_all {
                ("yellow", "Catch-all domain — verify cautiously".to_string())
            } else if is_role_based {
                ("yellow", "Generic role inbox (low reply rate)".to_string())
            } else if email_status == "verified" {
                let jur_note = jurisdiction.as_deref().unwrap_or("global");
                if eligibility_result.as_deref() == Some("eligible") {
                    ("green", "Ready — verified & basis on file".to_string())
                } else if jur_note.eq_ignore_ascii_case("us_can_spam") {
                    ("green", "Ready — verified direct email (US CAN-SPAM)".to_string())
                } else {
                    (
                        "green",
                        format!("Ready — verified direct email ({jur_note} note)"),
                    )
                }
            } else {
                ("yellow", "Checking email reachability".to_string())
            };

            out.push(CuratedLead {
                contact_id: r.get("contact_id"),
                company_id: r.get("company_id"),
                company_name: r.get("company_name"),
                company_domain: r.get("company_domain"),
                company_score: r.get("company_score"),
                company_status,
                industry: r.get("industry"),
                city: r.get("city"),
                country: r.get("country"),
                employee_range: r.get("employee_range"),
                collection_source: r.get("collection_source"),
                pain_point: r.get("pain_point"),
                pitch_summary: r.get("pitch_summary"),
                full_name: r.get("full_name"),
                job_title: r.get("job_title"),
                seniority: r.get("seniority"),
                email: r.get("email"),
                phone: r.get("phone"),
                linkedin_url: linkedin_val,
                email_status,
                bounce_risk,
                is_role_based,
                catch_all,
                eligibility_result,
                jurisdiction,
                legal_basis: r.get("legal_basis"),
                eligibility_reason: r.get("eligibility_reason"),
                is_suppressed,
                signal: signal.to_string(),
                readiness_label,
            });
        }
        Ok(out)
    }
}

fn row_to_contact(r: &sqlx::sqlite::SqliteRow) -> Contact {
    Contact {
        id: r.get("id"),
        company_id: r.get("company_id"),
        first_name: r.get("first_name"),
        last_name: r.get("last_name"),
        full_name: r.get("full_name"),
        job_title: r.get("job_title"),
        seniority: r.get("seniority"),
        email: r.get("email"),
        email_status: r.get("email_status"),
        phone: r.get("phone"),
        linkedin_url: r.get("linkedin_url"),
        country: r.get("country"),
        created_at: r.get("created_at"),
        updated_at: r.get("updated_at"),
    }
}

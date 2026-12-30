use crate::{build_enrichment_config, get_secret_nonblocking, AppServices};
use database::{AgencyRepo, Database, EmailRepo};
use domain::{
    compute_draft_hash, new_id, now_iso, DomainError, DomainResult, OutboundMessage, SecretStore,
};
use email_engine::{EmailService, SendPulseEmailProvider};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::Row;
use std::collections::HashSet;
use std::sync::Arc;

const CONFIG_KEY: &str = "outreach_autopilot_config";
const STATE_KEY: &str = "outreach_autopilot_state";
const ROLE_PREFIXES: &[&str] = &[
    "info", "sales", "hello", "support", "contact", "contacto", "comercial", "enquiries",
    "inquiries", "admin", "office", "hr", "team", "sekretariat", "marketing", "billing",
    "jobs", "careers", "press", "media", "legal", "privacy", "noreply", "no-reply", "help",
    "service", "orders", "reception", "mail", "general", "hi", "hey",
];
const FREE_DOMAINS: &[&str] = &[
    "gmail.com", "googlemail.com", "yahoo.com", "yahoo.co.uk", "hotmail.com", "outlook.com",
    "live.com", "icloud.com", "me.com", "aol.com", "proton.me", "protonmail.com",
];
const COMPETITOR_KEYWORDS: &[&str] = &[
    "software agency", "web agency", "ai agency", "consulting group", "dev agency",
    "advertising agency", "digital agency",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutreachAutopilotConfig {
    pub enabled: bool,
    pub warmup_start_date: Option<String>,
    pub week1_daily_cap: u64,
    pub ramp_weekly_step: u64,
    pub max_daily_cap: u64,
    pub monthly_provider_cap: u64,
    pub min_spacing_minutes: u64,
    pub one_per_company: bool,
    pub send_window_start_utc: u8,
    pub send_window_end_utc: u8,
    pub auto_reply_mode: String, // "draft_only" | "auto_safe"
}

impl Default for OutreachAutopilotConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            warmup_start_date: None,
            week1_daily_cap: 20,
            ramp_weekly_step: 10,
            max_daily_cap: 100,
            monthly_provider_cap: 12_000,
            min_spacing_minutes: 20,
            one_per_company: true,
            send_window_start_utc: 13,
            send_window_end_utc: 21,
            auto_reply_mode: "draft_only".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutopilotCandidate {
    pub contact_id: String,
    pub company_id: String,
    pub full_name: String,
    pub job_title: Option<String>,
    pub email: String,
    pub company_name: String,
    pub country: Option<String>,
    pub opp_title: String,
    pub opp_status: String,
    pub relevance_score: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutopilotStatus {
    pub config: OutreachAutopilotConfig,
    pub sender_email: Option<String>,
    pub reply_inbox_connected: bool,
    pub reply_inbox_mode: String,
    pub warmup_week: u64,
    pub effective_daily_cap: u64,
    pub sent_today: u64,
    pub sent_this_month: u64,
    pub remaining_today: u64,
    pub eligible_pool_count: u64,
    pub last_send_at: Option<String>,
    pub last_cycle_at: Option<String>,
    pub last_note: Option<String>,
    pub replies_drafted: u64,
    pub in_send_window: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AutopilotCycleResult {
    pub action: String,
    pub sent_to: Option<String>,
    pub subject: Option<String>,
    pub replies_drafted: u64,
    pub auto_suppressed: u64,
    pub note: String,
}

pub fn compute_effective_daily_cap(cfg: &OutreachAutopilotConfig, now: chrono::DateTime<chrono::Utc>) -> (u64, u64) {
    let start = cfg
        .warmup_start_date
        .as_deref()
        .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.with_timezone(&chrono::Utc))
        .unwrap_or(now);
    let days_elapsed = now.signed_duration_since(start).num_days().max(0) as u64;
    let week = (days_elapsed / 7) + 1;
    // Stay strictly at week1_daily_cap (default 20/day) for the first 3 full weeks.
    let cap = if week <= 3 {
        cfg.week1_daily_cap
    } else {
        let extra_weeks = week - 3;
        (cfg.week1_daily_cap + extra_weeks * cfg.ramp_weekly_step).min(cfg.max_daily_cap)
    };
    (week, cap.min(cfg.max_daily_cap.max(1)))
}

fn is_clean_direct_email(email: &str) -> bool {
    let lower = email.trim().to_lowercase();
    let Some((local, domain)) = lower.split_once('@') else {
        return false;
    };
    if local.is_empty() || domain.is_empty() || !domain.contains('.') {
        return false;
    }
    if ROLE_PREFIXES.contains(&local) {
        return false;
    }
    if FREE_DOMAINS.contains(&domain) {
        return false;
    }
    if domain.ends_with(".edu")
        || domain.contains(".edu.")
        || domain.ends_with(".gov")
        || domain.contains(".gov.")
    {
        return false;
    }
    true
}

fn is_likely_competitor(company_name: &str, job_title: &str) -> bool {
    let hay = format!("{} {}", company_name, job_title).to_lowercase();
    COMPETITOR_KEYWORDS.iter().any(|k| hay.contains(k))
        || hay.ends_with(" dev")
        || hay.contains(" dev ")
}

fn in_utc_window(cfg: &OutreachAutopilotConfig, hour: u8) -> bool {
    if cfg.send_window_start_utc == cfg.send_window_end_utc {
        return true;
    }
    if cfg.send_window_start_utc < cfg.send_window_end_utc {
        hour >= cfg.send_window_start_utc && hour < cfg.send_window_end_utc
    } else {
        hour >= cfg.send_window_start_utc || hour < cfg.send_window_end_utc
    }
}

pub async fn load_autopilot_config(db: &Database) -> OutreachAutopilotConfig {
    let repo = AgencyRepo::new(db.clone());
    repo.get_setting(CONFIG_KEY)
        .await
        .ok()
        .flatten()
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default()
}

pub async fn save_autopilot_config(
    db: &Database,
    mut cfg: OutreachAutopilotConfig,
) -> DomainResult<OutreachAutopilotConfig> {
    cfg.week1_daily_cap = cfg.week1_daily_cap.clamp(1, 200);
    cfg.max_daily_cap = cfg.max_daily_cap.clamp(cfg.week1_daily_cap, 500);
    cfg.monthly_provider_cap = cfg.monthly_provider_cap.clamp(100, 100_000);
    cfg.min_spacing_minutes = cfg.min_spacing_minutes.clamp(5, 240);
    if cfg.auto_reply_mode != "auto_safe" {
        cfg.auto_reply_mode = "draft_only".to_string();
    }
    if cfg.enabled && cfg.warmup_start_date.is_none() {
        cfg.warmup_start_date = Some(now_iso());
    }
    let repo = AgencyRepo::new(db.clone());
    repo.set_setting(CONFIG_KEY, serde_json::to_value(&cfg).unwrap_or_default())
        .await?;
    Ok(cfg)
}

async fn already_contacted_sets(db: &Database) -> (HashSet<String>, HashSet<String>, HashSet<String>) {
    let mut emails = HashSet::new();
    let mut contacts = HashSet::new();
    let mut companies = HashSet::new();

    if let Ok(rows) = sqlx::query(
        "SELECT om.contact_id, LOWER(TRIM(c.email)) AS email, c.company_id
         FROM outbound_messages om
         JOIN contacts c ON c.id = om.contact_id
         WHERE om.status IN ('draft', 'approved', 'queued', 'sending', 'sent')",
    )
    .fetch_all(db.pool())
    .await
    {
        for r in rows {
            contacts.insert(r.get::<String, _>("contact_id"));
            companies.insert(r.get::<String, _>("company_id"));
            if let Some(em) = r.get::<Option<String>, _>("email") {
                if !em.is_empty() {
                    emails.insert(em);
                }
            }
        }
    }

    if let Ok(rows) = sqlx::query(
        "SELECT DISTINCT LOWER(TRIM(email_normalized)) AS em, contact_id FROM email_events
         WHERE email_normalized IS NOT NULL AND event_type IN ('sent','delivered','opened','clicked','bounced','unsubscribe','complaint')",
    )
    .fetch_all(db.pool())
    .await
    {
        for r in rows {
            if let Some(em) = r.get::<Option<String>, _>("em") {
                if !em.is_empty() {
                    emails.insert(em);
                }
            }
            if let Some(cid) = r.get::<Option<String>, _>("contact_id") {
                contacts.insert(cid);
            }
        }
    }

    if let Ok(rows) = sqlx::query("SELECT email_normalized FROM suppressions")
        .fetch_all(db.pool())
        .await
    {
        for r in rows {
            emails.insert(r.get::<String, _>("email_normalized").trim().to_lowercase());
        }
    }

    // Also include company_ids for any already-contacted email addresses
    if !emails.is_empty() {
        if let Ok(rows) = sqlx::query("SELECT LOWER(TRIM(email)) AS em, company_id FROM contacts WHERE email IS NOT NULL")
            .fetch_all(db.pool())
            .await
        {
            for r in rows {
                if let Some(em) = r.get::<Option<String>, _>("em") {
                    if emails.contains(&em) {
                        companies.insert(r.get::<String, _>("company_id"));
                    }
                }
            }
        }
    }

    (emails, contacts, companies)
}

pub async fn list_next_candidates(
    db: &Database,
    one_per_company: bool,
    limit: usize,
) -> DomainResult<Vec<AutopilotCandidate>> {
    let (used_emails, used_contacts, used_companies) = already_contacted_sets(db).await;

    let rows = sqlx::query(
        "SELECT c.id AS contact_id, c.company_id, c.full_name, c.job_title, c.email,
                co.name AS company_name, co.country,
                o.title AS opp_title, o.status AS opp_status, o.relevance_score
         FROM contacts c
         JOIN companies co ON co.id = c.company_id
         JOIN opportunities o ON o.company_id = co.id
         JOIN (
             SELECT contact_id, status, MAX(checked_at) AS mx
             FROM email_verifications
             GROUP BY contact_id
         ) ev ON ev.contact_id = c.id
         WHERE o.status IN ('approved', 'qualified')
           AND ev.status IN ('verified', 'valid', 'deliverable', 'ok')
           AND c.email IS NOT NULL AND TRIM(c.email) != ''
           AND c.id != 'c-salim-test'
           AND TRIM(COALESCE(c.full_name, '')) LIKE '% %'
         ORDER BY CASE o.status WHEN 'approved' THEN 0 ELSE 1 END, o.relevance_score DESC",
    )
    .fetch_all(db.pool())
    .await
    .map_err(|e| DomainError::Storage(e.to_string()))?;

    let mut seen_co: HashSet<String> = HashSet::new();
    let mut seen_em: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    for r in rows {
        let cid: String = r.get("contact_id");
        let co_id: String = r.get("company_id");
        let email: String = r.get("email");
        let email_norm = email.trim().to_lowercase();
        let company_name: String = r.get("company_name");
        let job_title: Option<String> = r.get("job_title");

        if used_contacts.contains(&cid)
            || used_emails.contains(&email_norm)
            || seen_em.contains(&email_norm)
        {
            continue;
        }
        if one_per_company && (used_companies.contains(&co_id) || seen_co.contains(&co_id)) {
            continue;
        }
        if !is_clean_direct_email(&email_norm) {
            continue;
        }
        if is_likely_competitor(&company_name, job_title.as_deref().unwrap_or("")) {
            continue;
        }
        seen_em.insert(email_norm);
        seen_co.insert(co_id.clone());
        out.push(AutopilotCandidate {
            contact_id: cid,
            company_id: co_id,
            full_name: r.get("full_name"),
            job_title,
            email: email.trim().to_string(),
            company_name,
            country: r.get("country"),
            opp_title: r.get("opp_title"),
            opp_status: r.get("opp_status"),
            relevance_score: r.get("relevance_score"),
        });
        if out.len() >= limit {
            break;
        }
    }
    Ok(out)
}

async fn count_sends(db: &Database) -> (u64, u64, Option<String>) {
    let today_prefix = chrono::Utc::now().format("%Y-%m-%d").to_string();
    let month_prefix = chrono::Utc::now().format("%Y-%m").to_string();
    let sent_today: i64 = sqlx::query(
        "SELECT COUNT(*) AS cnt FROM outbound_messages
         WHERE status IN ('sent','sending','queued')
           AND COALESCE(sent_at, created_at) LIKE ? || '%'",
    )
    .bind(&today_prefix)
    .fetch_one(db.pool())
    .await
    .map(|r| r.get("cnt"))
    .unwrap_or(0);
    let sent_month: i64 = sqlx::query(
        "SELECT COUNT(*) AS cnt FROM outbound_messages
         WHERE status IN ('sent','sending','queued')
           AND COALESCE(sent_at, created_at) LIKE ? || '%'",
    )
    .bind(&month_prefix)
    .fetch_one(db.pool())
    .await
    .map(|r| r.get("cnt"))
    .unwrap_or(0);
    let last_send_at: Option<String> = sqlx::query(
        "SELECT MAX(COALESCE(sent_at, created_at)) AS ts FROM outbound_messages
         WHERE status IN ('sent','sending','queued')",
    )
    .fetch_optional(db.pool())
    .await
    .ok()
    .flatten()
    .and_then(|r| r.get("ts"));
    (sent_today.max(0) as u64, sent_month.max(0) as u64, last_send_at)
}

pub async fn get_autopilot_status(db: &Database, secrets: &Arc<dyn SecretStore>) -> DomainResult<AutopilotStatus> {
    let cfg = load_autopilot_config(db).await;
    let now = chrono::Utc::now();
    let (warmup_week, effective_daily_cap) = compute_effective_daily_cap(&cfg, now);
    let (sent_today, sent_this_month, last_send_at) = count_sends(db).await;
    let pool = list_next_candidates(db, cfg.one_per_company, 500).await?;
    let email_repo = EmailRepo::new(db.clone());
    let accounts = email_repo.list_accounts().await.unwrap_or_default();
    let sender_email = accounts
        .iter()
        .find(|a| a.provider_type == "sendpulse_api" && a.status == "ready")
        .or_else(|| accounts.iter().find(|a| a.status == "ready"))
        .map(|a| a.email_address.clone());
    let has_cf_worker = get_secret_nonblocking(secrets, "website/booking-sync-token")
        .await
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    let has_imap = accounts
        .iter()
        .any(|a| a.imap_host.is_some() || a.provider_type == "gmail_oauth");
    let (reply_inbox_connected, reply_inbox_mode) = if has_cf_worker {
        (true, "Cloudflare → SendPulse".to_string())
    } else if has_imap {
        (true, "IMAP / Gmail".to_string())
    } else {
        (false, "Not connected".to_string())
    };
    let state = AgencyRepo::new(db.clone())
        .get_setting(STATE_KEY)
        .await
        .ok()
        .flatten()
        .unwrap_or_default();
    let hour_utc = chrono::Timelike::hour(&now) as u8;

    Ok(AutopilotStatus {
        remaining_today: effective_daily_cap.saturating_sub(sent_today),
        warmup_week,
        effective_daily_cap,
        sent_today,
        sent_this_month,
        eligible_pool_count: pool.len() as u64,
        sender_email,
        reply_inbox_connected,
        reply_inbox_mode,
        last_send_at,
        last_cycle_at: state["last_cycle_at"].as_str().map(str::to_string),
        last_note: state["last_note"].as_str().map(str::to_string),
        replies_drafted: state["replies_drafted"].as_u64().unwrap_or(0),
        in_send_window: in_utc_window(&cfg, hour_utc),
        config: cfg,
    })
}

pub fn is_meeting_agreement(subject: &str, body: &str) -> bool {
    let text = format!("{subject} {body}").to_lowercase();
    let blockers = [
        "can't", "cannot", "couldn't", "not ", "no,", "no.", "cancel", "reschedule",
        "postpone", "busy", "conflict", "different time", "another time", "stop",
        "unsubscribe", "wrong person", "don't",
    ];
    if blockers.iter().any(|b| text.contains(b)) {
        return false;
    }
    let agrees = [
        "yes", "sounds good", "works for me", "that works", "confirmed", "confirm",
        "agreed", "let's meet", "lets meet", "see you", "locked in", "booked",
        "good for me", "perfect", "great time", "count me in",
    ];
    agrees.iter().any(|a| text.contains(a))
}

pub fn is_safe_booking_reply(subject: &str, body: &str, classification: &str) -> bool {
    let cls = classification.trim().to_lowercase();
    if !(cls.contains("interest") || cls.contains("meeting") || cls.contains("positive")) {
        return false;
    }
    let text = format!("{subject} {body}").to_lowercase();
    let sensitive = [
        "price", "pricing", "cost", "budget", "quote", "discount", "rate", "hourly",
        "contract", "nda", "msa", "legal", "terms", "invoice", "refund", "guarantee",
        "compliance", "hipaa", "soc2", "gdpr", "custom scope", "proposal", "unsubscribe",
        "stop", "complaint", "angry", "spam",
    ];
    !sensitive.iter().any(|k| text.contains(k))
}

async fn draft_smart_replies(
    db: &Database,
    secrets: &Arc<dyn SecretStore>,
    local_ai_enabled: bool,
    auto_reply_mode: &str,
) -> (u64, u64) {
    let mut drafted = 0u64;
    let mut suppressed = 0u64;
    let rows = sqlx::query(
        "SELECT m.id, m.sender, m.subject, m.body_text, m.classification, t.contact_id
         FROM inbound_messages m
         JOIN email_threads t ON t.id = m.thread_id
         WHERE m.requires_review = 1
         ORDER BY m.received_at ASC
         LIMIT 5",
    )
    .fetch_all(db.pool())
    .await
    .unwrap_or_default();

    if rows.is_empty() {
        return (0, 0);
    }
    let email_repo = EmailRepo::new(db.clone());
    let default_acct = email_repo
        .list_accounts()
        .await
        .ok()
        .and_then(|v| v.into_iter().find(|a| a.provider_type == "sendpulse_api" && a.status == "ready"));
    let agency_ctx = AgencyRepo::new(db.clone())
        .get_agency_profile()
        .await
        .ok()
        .flatten()
        .map(|a| format!("{} — {} (CTA: https://cogwright.online/contact/)", a.name, a.description.unwrap_or_default()))
        .unwrap_or_else(|| "Cogwright — AI engineering & automation (CTA: https://cogwright.online/contact/)".into());
    let enrich = build_enrichment_config(db, secrets, local_ai_enabled).await;
    let cloud_ref = enrich
        .cloud_llm
        .as_ref()
        .map(|(n, u, k, m)| (n.as_str(), u.as_str(), k.as_str(), m.as_str()));

    for r in rows {
        let mid: String = r.get("id");
        let sender: String = r.get::<Option<String>, _>("sender").unwrap_or_default();
        let subj: String = r.get::<Option<String>, _>("subject").unwrap_or_default();
        let body: String = r.get::<Option<String>, _>("body_text").unwrap_or_default();
        let class: String = r.get::<Option<String>, _>("classification").unwrap_or_else(|| "question".into());
        let cid: Option<String> = r.get("contact_id");
        let lower_body = body.to_lowercase();
        let sender_norm = sender.trim().to_lowercase();

        if class == "unsubscribe" || lower_body.contains("unsubscribe") || lower_body.trim() == "stop" {
            if sender_norm.contains('@') {
                let _ = sqlx::query(
                    "INSERT INTO suppressions (id, email_normalized, reason, source, created_at)
                     VALUES (?, ?, 'Replied stop/unsubscribe', 'autopilot_reply', ?)
                     ON CONFLICT(email_normalized) DO NOTHING",
                )
                .bind(new_id())
                .bind(&sender_norm)
                .bind(now_iso())
                .execute(db.pool())
                .await;
                suppressed += 1;
            }
            let _ = sqlx::query("UPDATE inbound_messages SET requires_review = 0 WHERE id = ?")
                .bind(&mid)
                .execute(db.pool())
                .await;
            continue;
        }

        // 1) Auto-confirm tentative meeting when client agrees (creates real Google Meet invite when GCal is connected!)
        if is_meeting_agreement(&subj, &body) {
            let pattern = format!("%{sender_norm}%");
            let tentative_id: Option<String> = sqlx::query(
                "SELECT id FROM meetings
                 WHERE status = 'tentative'
                   AND ((contact_id IS NOT NULL AND contact_id = ?) OR LOWER(COALESCE(notes, '')) LIKE ?)
                 ORDER BY scheduled_at ASC LIMIT 1",
            )
            .bind(&cid)
            .bind(&pattern)
            .fetch_optional(db.pool())
            .await
            .ok()
            .flatten()
            .map(|mr| mr.get("id"));
            if let Some(meeting_id) = tentative_id {
                let _ = crate::google_calendar::confirm_meeting_with_google_meet(
                    db,
                    secrets,
                    &meeting_id,
                )
                .await;
            }
        }

        // 2) Safe auto-reply for simple interested/meeting replies when user enables `auto_safe`
        let already_auto_replied: bool = sqlx::query(
            "SELECT id FROM audit_logs WHERE action = 'autopilot_auto_reply' AND entity_id = ? LIMIT 1",
        )
        .bind(&mid)
        .fetch_optional(db.pool())
        .await
        .ok()
        .flatten()
        .is_some();

        if auto_reply_mode == "auto_safe"
            && !already_auto_replied
            && is_safe_booking_reply(&subj, &body, &class)
            && sender_norm.contains('@')
        {
            if let Some(ref acct) = default_acct {
                if let Some(ref kc_ref) = acct.keychain_reference {
                    if let Ok(provider) = SendPulseEmailProvider::from_secret_store(
                        kc_ref,
                        Some("Salim Reza".into()),
                        secrets.as_ref(),
                    ) {
                        let text = "Thanks for getting back to me!\n\nYou can pick whichever 30-minute slot works best for you here (it handles your timezone automatically): https://cogwright.online/contact/\n\nOnce you pick a time and confirm, I'll send over the Google Meet invite.\n\nBest,\nSalim Reza\nCogwright";
                        let html = "<p>Thanks for getting back to me!</p><p>You can pick whichever 30-minute slot works best for you here (it handles your timezone automatically): <a href=\"https://cogwright.online/contact/\">Book a time</a></p><p>Once you pick a time and confirm, I'll send over the Google Meet invite.</p><p>Best,<br/>Salim Reza<br/>Cogwright</p>";
                        let reply_subj = if subj.to_lowercase().starts_with("re:") {
                            subj.clone()
                        } else {
                            format!("Re: {subj}")
                        };
                        let payload = domain::OutboundEmailPayload {
                            from_email: acct.email_address.clone(),
                            to_email: sender_norm.clone(),
                            reply_to: Some(acct.email_address.clone()),
                            subject: reply_subj,
                            text_body: text.into(),
                            html_body: Some(html.into()),
                            message_id_header: None,
                        };
                        if domain::EmailProvider::send(&provider, payload).await.is_ok() {
                            let _ = db
                                .log_audit(
                                    "autopilot_auto_reply",
                                    Some("inbound_message"),
                                    Some(&mid),
                                    Some(json!({ "to": sender_norm })),
                                )
                                .await;
                            let _ = sqlx::query("UPDATE inbound_messages SET requires_review = 0 WHERE id = ?")
                                .bind(&mid)
                                .execute(db.pool())
                                .await;
                            drafted += 1;
                            continue;
                        }
                    }
                }
            }
        }

        // 3) Otherwise draft a smart reply for human review in Inbox
        if let (Some(contact_id), Some(ref acct)) = (cid, &default_acct) {
            let reply = ai_engine::generate_reply_draft(
                cloud_ref,
                enrich.allow_local_ollama,
                &agency_ctx,
                &subj,
                &body,
                &class,
            )
            .await;
            let email_svc = EmailService::new(db.clone());
            let _ = email_svc
                .create_draft(
                    None,
                    contact_id,
                    acct.id.clone(),
                    reply.subject,
                    reply.text_body,
                    Some(reply.html_body),
                )
                .await;
            drafted += 1;
        }
        let _ = sqlx::query("UPDATE inbound_messages SET requires_review = 0 WHERE id = ?")
            .bind(&mid)
            .execute(db.pool())
            .await;
    }
    (drafted, suppressed)
}

fn plain_primary_text(body: &str) -> (String, String) {
    let mut clean = body.trim().to_string();
    if !clean.to_lowercase().contains("cogwright.online/contact") {
        clean.push_str("\n\nIf you'd like to compare notes, you can grab a quick slot here: https://cogwright.online/contact/");
    }
    if !clean.to_lowercase().contains("reply stop") {
        clean.push_str("\n\nIf this isn't relevant, reply stop anytime.");
    }
    let html = clean
        .split("\n\n")
        .map(|p| format!("<p>{}</p>", p.replace('\n', "<br>")))
        .collect::<Vec<_>>()
        .join("");
    (clean, html)
}

pub async fn run_autopilot_cycle(
    db: &Database,
    secrets: &Arc<dyn SecretStore>,
    local_ai_enabled: bool,
    force_ignore_window: bool,
) -> DomainResult<AutopilotCycleResult> {
    let cfg = load_autopilot_config(db).await;
    let now = chrono::Utc::now();
    let now_s = now.to_rfc3339();
    let agency = AgencyRepo::new(db.clone());

    // Always triage inbound replies into meeting auto-confirmations, smart drafts, or auto-suppressions.
    let (replies_drafted, auto_suppressed) =
        draft_smart_replies(db, secrets, local_ai_enabled, &cfg.auto_reply_mode).await;

    if !cfg.enabled {
        let note = "Autopilot paused (enable in Analytics → Outreach Autopilot)".to_string();
        let _ = agency
            .set_setting(STATE_KEY, json!({ "last_cycle_at": now_s, "last_note": note, "replies_drafted": replies_drafted }))
            .await;
        return Ok(AutopilotCycleResult {
            action: "paused".into(),
            sent_to: None,
            subject: None,
            replies_drafted,
            auto_suppressed,
            note,
        });
    }

    let (_, daily_cap) = compute_effective_daily_cap(&cfg, now);
    let (sent_today, sent_month, last_send_at) = count_sends(db).await;
    if sent_today >= daily_cap {
        let note = format!("Warm-up daily cap reached ({sent_today}/{daily_cap} today)");
        let _ = agency.set_setting(STATE_KEY, json!({ "last_cycle_at": now_s, "last_note": note, "replies_drafted": replies_drafted })).await;
        return Ok(AutopilotCycleResult { action: "cap_reached".into(), sent_to: None, subject: None, replies_drafted, auto_suppressed, note });
    }
    if sent_month >= cfg.monthly_provider_cap {
        let note = format!("SendPulse monthly cap reached ({sent_month}/{})", cfg.monthly_provider_cap);
        let _ = agency.set_setting(STATE_KEY, json!({ "last_cycle_at": now_s, "last_note": note, "replies_drafted": replies_drafted })).await;
        return Ok(AutopilotCycleResult { action: "monthly_cap".into(), sent_to: None, subject: None, replies_drafted, auto_suppressed, note });
    }
    let hour_utc = chrono::Timelike::hour(&now) as u8;
    if !force_ignore_window && !in_utc_window(&cfg, hour_utc) {
        let note = format!("Outside UTC send window ({:02}:00–{:02}:00)", cfg.send_window_start_utc, cfg.send_window_end_utc);
        let _ = agency.set_setting(STATE_KEY, json!({ "last_cycle_at": now_s, "last_note": note, "replies_drafted": replies_drafted })).await;
        return Ok(AutopilotCycleResult { action: "outside_window".into(), sent_to: None, subject: None, replies_drafted, auto_suppressed, note });
    }
    if let Some(last_ts) = last_send_at.as_deref() {
        if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(last_ts) {
            let mins = now.signed_duration_since(dt.with_timezone(&chrono::Utc)).num_minutes();
            if mins < cfg.min_spacing_minutes as i64 {
                let wait = cfg.min_spacing_minutes as i64 - mins;
                let note = format!("Pacing guard: waiting {wait}m before next send");
                let _ = agency.set_setting(STATE_KEY, json!({ "last_cycle_at": now_s, "last_note": note, "replies_drafted": replies_drafted })).await;
                return Ok(AutopilotCycleResult { action: "spacing_wait".into(), sent_to: None, subject: None, replies_drafted, auto_suppressed, note });
            }
        }
    }

    let email_repo = EmailRepo::new(db.clone());
    let Some(acct) = email_repo
        .list_accounts()
        .await
        .ok()
        .and_then(|v| v.into_iter().find(|a| a.provider_type == "sendpulse_api" && a.status == "ready"))
    else {
        return Err(DomainError::Validation("no ready SendPulse sender account found".into()));
    };
    let Some(kc_ref) = acct.keychain_reference.clone() else {
        return Err(DomainError::Security("SendPulse account missing Keychain key".into()));
    };
    let Some(_key) = get_secret_nonblocking(secrets, &kc_ref).await else {
        return Err(DomainError::Security("SendPulse API key unavailable in Keychain".into()));
    };

    let candidates = list_next_candidates(db, cfg.one_per_company, 1).await?;
    let Some(cand) = candidates.into_iter().next() else {
        let note = "No new uncontacted verified named decision-makers left in pool".to_string();
        let _ = agency.set_setting(STATE_KEY, json!({ "last_cycle_at": now_s, "last_note": note, "replies_drafted": replies_drafted })).await;
        return Ok(AutopilotCycleResult { action: "empty_pool".into(), sent_to: None, subject: None, replies_drafted, auto_suppressed, note });
    };

    // Generate short Primary-tab-friendly personalized email.
    let agency_ctx = agency
        .get_agency_profile()
        .await
        .ok()
        .flatten()
        .map(|a| format!("{} — {} ({})", a.name, a.description.unwrap_or_default(), a.positioning.unwrap_or_default()))
        .unwrap_or_else(|| "Cogwright — AI engineering & automation".into());
    let enrich = build_enrichment_config(db, secrets, local_ai_enabled).await;
    let cloud_ref = enrich.cloud_llm.as_ref().map(|(n, u, k, m)| (n.as_str(), u.as_str(), k.as_str(), m.as_str()));
    let draft = ai_engine::generate_outreach_draft(
        cloud_ref,
        enrich.allow_local_ollama,
        &agency_ctx,
        &cand.full_name,
        &cand.company_name,
        &cand.opp_title,
        "Share a concise, practical idea tailored to their operations.",
        "Verified named decision-maker at an active B2B company",
    )
    .await;
    let (text_body, html_body) = plain_primary_text(&draft.text_body);
    let subject = draft.subject.trim().to_string();
    let msg_id = new_id();
    let hash = compute_draft_hash(&subject, &text_body, &html_body);
    let out_msg = OutboundMessage {
        id: msg_id.clone(),
        campaign_id: None,
        contact_id: cand.contact_id.clone(),
        account_id: acct.id.clone(),
        subject: Some(subject.clone()),
        html_body: Some(html_body),
        text_body: Some(text_body),
        status: "approved".into(),
        approved_version_hash: Some(hash),
        approved_at: Some(now_s.clone()),
        scheduled_at: Some(now_s.clone()),
        sent_at: None,
        provider_message_id: None,
        created_at: now_s.clone(),
    };
    email_repo.create_outbound_draft(&out_msg).await?;
    let _ = db
        .log_audit(
            "autopilot_send",
            Some("outbound_message"),
            Some(&msg_id),
            Some(json!({ "to": cand.email, "company": cand.company_name, "daily_cap": daily_cap })),
        )
        .await;

    let provider = SendPulseEmailProvider::from_secret_store(&kc_ref, Some("Salim Reza".into()), secrets.as_ref())?;
    let email_svc = EmailService::new(db.clone());
    let send_res = email_svc.send_approved_message(&msg_id, &provider, false).await?;
    let note = format!(
        "Sent to {} ({}) · id={}",
        cand.full_name,
        cand.company_name,
        send_res.provider_message_id.as_deref().unwrap_or("ok")
    );
    let _ = agency
        .set_setting(STATE_KEY, json!({ "last_cycle_at": now_s, "last_note": note, "replies_drafted": replies_drafted }))
        .await;

    Ok(AutopilotCycleResult {
        action: "sent".into(),
        sent_to: Some(cand.email),
        subject: Some(subject),
        replies_drafted,
        auto_suppressed,
        note,
    })
}

impl AppServices {
    pub async fn get_autopilot_status(&self) -> DomainResult<AutopilotStatus> {
        get_autopilot_status(&self.db, &self.secrets).await
    }

    pub async fn save_autopilot_config(
        &self,
        config: OutreachAutopilotConfig,
    ) -> DomainResult<AutopilotStatus> {
        save_autopilot_config(&self.db, config).await?;
        get_autopilot_status(&self.db, &self.secrets).await
    }

    pub async fn preview_autopilot_candidates(&self, limit: usize) -> DomainResult<Vec<AutopilotCandidate>> {
        let cfg = load_autopilot_config(&self.db).await;
        list_next_candidates(&self.db, cfg.one_per_company, limit.clamp(1, 50)).await
    }

    pub async fn run_autopilot_cycle_now(&self) -> DomainResult<AutopilotCycleResult> {
        run_autopilot_cycle(
            &self.db,
            &self.secrets,
            self.local_ai_enabled.load(std::sync::atomic::Ordering::SeqCst),
            true,
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warmup_holds_20_per_day_for_first_three_weeks() {
        let now = chrono::Utc::now();
        let cfg = OutreachAutopilotConfig {
            warmup_start_date: Some(now.to_rfc3339()),
            week1_daily_cap: 20,
            ramp_weekly_step: 10,
            max_daily_cap: 100,
            ..Default::default()
        };
        assert_eq!(compute_effective_daily_cap(&cfg, now), (1, 20));
        assert_eq!(compute_effective_daily_cap(&cfg, now + chrono::Duration::days(14)), (3, 20));
        assert_eq!(compute_effective_daily_cap(&cfg, now + chrono::Duration::days(21)), (4, 30));
        assert_eq!(compute_effective_daily_cap(&cfg, now + chrono::Duration::days(28)), (5, 40));
    }

    #[test]
    fn email_hygiene_blocks_roles_freemail_and_edu() {
        assert!(is_clean_direct_email("rob.gottschalk@saascg.com"));
        assert!(!is_clean_direct_email("info@company.com"));
        assert!(!is_clean_direct_email("comercial@agency.dev"));
        assert!(!is_clean_direct_email("founder@gmail.com"));
        assert!(!is_clean_direct_email("dean@university.edu"));
    }

    #[tokio::test]
    async fn anti_duplicate_blocks_same_person_and_same_company() {
        let db = Database::open_in_memory().await.unwrap();
        let now = now_iso();
        sqlx::query("INSERT INTO companies (id, name, normalized_name, created_at, updated_at) VALUES ('co1', 'Acme Ops', 'acme ops', ?, ?)")
            .bind(&now).bind(&now).execute(db.pool()).await.unwrap();
        sqlx::query("INSERT INTO services (id, name, category, created_at) VALUES ('s1', 'AI Agents', 'ai', ?)")
            .bind(&now).execute(db.pool()).await.unwrap();
        sqlx::query("INSERT INTO opportunities (id, company_id, service_id, title, status, relevance_score, created_at, updated_at) VALUES ('o1', 'co1', 's1', 'Automate dispatch', 'approved', 95, ?, ?)")
            .bind(&now).bind(&now).execute(db.pool()).await.unwrap();
        sqlx::query("INSERT INTO contacts (id, company_id, full_name, job_title, email, created_at, updated_at) VALUES ('c1', 'co1', 'Ada Lovelace', 'CEO', 'ada@acme.io', ?, ?), ('c2', 'co1', 'Grace Hopper', 'COO', 'grace@acme.io', ?, ?)")
            .bind(&now).bind(&now).bind(&now).bind(&now).execute(db.pool()).await.unwrap();
        sqlx::query("INSERT INTO email_verifications (id, contact_id, email, status, checked_at) VALUES ('v1', 'c1', 'ada@acme.io', 'verified', ?), ('v2', 'c2', 'grace@acme.io', 'verified', ?)")
            .bind(&now).bind(&now).execute(db.pool()).await.unwrap();

        let initial = list_next_candidates(&db, true, 10).await.unwrap();
        assert_eq!(initial.len(), 1); // only 1 per company

        // Once Ada receives an event, Grace at the same company is also blocked when one_per_company = true.
        sqlx::query("INSERT INTO email_events (id, event_type, event_time, contact_id, email_normalized, remote_id) VALUES ('e1', 'sent', ?, 'c1', 'ada@acme.io', 1)")
            .bind(&now).execute(db.pool()).await.unwrap();
        let after = list_next_candidates(&db, true, 10).await.unwrap();
        assert!(after.is_empty());
    }

    #[test]
    fn meeting_agreement_detects_yes_and_blocks_negations() {
        assert!(is_meeting_agreement("Re: Discovery Call", "Yes, Tuesday works for me!"));
        assert!(is_meeting_agreement("Re: Call", "Sounds good, see you then."));
        assert!(is_meeting_agreement("Re: Call", "Confirmed, let's meet."));
        assert!(!is_meeting_agreement("Re: Call", "Sorry, I can't make Tuesday, can we reschedule?"));
        assert!(!is_meeting_agreement("Re: Call", "No, not interested. Please stop."));
        assert!(!is_meeting_agreement("Re: Call", "Please cancel this call."));
    }

    #[test]
    fn safe_booking_reply_blocks_pricing_and_legal() {
        assert!(is_safe_booking_reply("Re: Idea", "Interested! Let's chat.", "interested"));
        assert!(is_safe_booking_reply("Re: Idea", "Happy to hop on a quick call", "meeting_request"));
        assert!(!is_safe_booking_reply("Re: Idea", "Sounds interesting, what's the pricing?", "interested"));
        assert!(!is_safe_booking_reply("Re: Idea", "Send over your NDA and contract first", "interested"));
        assert!(!is_safe_booking_reply("Re: Idea", "Please unsubscribe me", "unsubscribe"));
    }

    #[tokio::test]
    async fn client_agreement_reply_auto_flags_tentative_meeting_honestly() {
        let db = Database::open_in_memory().await.unwrap();
        let secrets: Arc<dyn SecretStore> = Arc::new(security::InMemorySecretStore::new());
        let now = now_iso();
        sqlx::query("INSERT INTO meetings (id, title, scheduled_at, duration_minutes, status, notes, created_at) VALUES ('m-auto', 'Call: Ada', '2027-01-12T15:00:00Z', 30, 'tentative', 'Email: ada@acme.io', ?)")
            .bind(&now).execute(db.pool()).await.unwrap();
        sqlx::query("INSERT INTO email_threads (id, subject, last_message_at, status) VALUES ('th-1', 'Re: Call', ?, 'open')")
            .bind(&now).execute(db.pool()).await.unwrap();
        sqlx::query("INSERT INTO inbound_messages (id, thread_id, provider_message_id, sender, subject, body_text, received_at, classification, requires_review) VALUES ('im-1', 'th-1', 'pm-1', 'ada@acme.io', 'Re: Call', 'Yes, that time works for me!', ?, 'interested', 1)")
            .bind(&now).execute(db.pool()).await.unwrap();

        let _ = draft_smart_replies(&db, &secrets, false, "draft_only").await;
        let status: String = sqlx::query_scalar("SELECT status FROM meetings WHERE id = 'm-auto'")
            .fetch_one(db.pool())
            .await
            .unwrap();
        assert_eq!(status, "agreed_pending_gcal");
    }
}

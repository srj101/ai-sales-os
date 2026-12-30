use crate::{get_secret_nonblocking, AppServices};
use database::Database;
use domain::{new_id, now_iso, DomainError, DomainResult, SecretStore};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::Row;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

const KC_BOOKING_TOKEN: &str = "website/booking-sync-token";
const SETTINGS_KEY: &str = "website_sync_status";
const SP_SYNC_SETTINGS_KEY: &str = "sendpulse_events_sync_status";
const SP_CURSOR_KEY: &str = "sendpulse_events_last_id";
const REPLIES_SYNC_SETTINGS_KEY: &str = "inbound_replies_sync_status";
const REPLIES_CURSOR_KEY: &str = "inbound_replies_last_id";
const DEFAULT_SITE_URL: &str = "https://cogwright.online";
const DND_COOLDOWN_DAYS: i64 = 7;
const DND_MAX_UNANSWERED_SENDS: i64 = 3;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WebsiteSyncStatus {
    pub configured: bool,
    pub site_url: String,
    pub last_sync_at: Option<String>,
    pub last_error: Option<String>,
    pub synced_count: u64,
}

#[derive(Debug, Clone, Deserialize)]
struct RemoteMeeting {
    id: i64,
    #[serde(default)]
    created_at: Option<String>,
    name: String,
    email: String,
    #[serde(default)]
    company: Option<String>,
    #[serde(default)]
    size: Option<String>,
    #[serde(default)]
    budget: Option<String>,
    #[serde(default)]
    message: Option<String>,
    #[serde(default)]
    preferred_slot: Option<String>,
    #[serde(default)]
    timezone: Option<String>,
    #[serde(default)]
    meeting_status: Option<String>,
    #[serde(default)]
    meeting_url: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct RemoteMeetingsResp {
    #[serde(default)]
    meetings: Vec<RemoteMeeting>,
}

fn sanitize_err(s: &str) -> String {
    s.chars().take(200).collect()
}

pub async fn run_website_meeting_sync(
    db: &Database,
    secrets: &Arc<dyn SecretStore>,
) -> DomainResult<u64> {
    let token = get_secret_nonblocking(secrets, KC_BOOKING_TOKEN)
        .await
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| DomainError::Security("website booking sync token not configured in Keychain".into()))?;
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| DomainError::Provider(e.to_string()))?;
    let url = format!("{DEFAULT_SITE_URL}/api/meetings");
    let resp = client
        .get(&url)
        .bearer_auth(token.trim())
        .send()
        .await
        .map_err(|e| DomainError::Provider(format!("website sync failed: {e}")))?;
    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(DomainError::Provider(format!(
            "website /api/meetings HTTP {status}: {}",
            sanitize_err(&body)
        )));
    }
    let parsed: RemoteMeetingsResp = resp
        .json()
        .await
        .map_err(|e| DomainError::Provider(format!("invalid meetings JSON: {e}")))?;

    let mut synced = 0u64;
    let now = now_iso();
    for m in parsed.meetings {
        let meeting_id = format!("web-lead-{}", m.id);
        let title = match m.company.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(co) => format!("Call: {} ({})", m.name.trim(), co),
            None => format!("Call: {}", m.name.trim()),
        };
        let scheduled_at = m
            .preferred_slot
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .or(m.created_at.as_deref())
            .unwrap_or(&now)
            .to_string();
        let mt_status = match m.meeting_status.as_deref().unwrap_or("requested") {
            "cancelled" => "cancelled",
            "completed" => "completed",
            "confirmed" => "confirmed",
            // Requested slots stay tentative until client agrees & Google Meet invite is created.
            _ => "tentative",
        };
        let notes = [
            format!("Email: {}", m.email.trim()),
            m.company.as_deref().map(|v| format!("Company: {v}")).unwrap_or_default(),
            m.size.as_deref().map(|v| format!("Team size: {v}")).unwrap_or_default(),
            m.budget.as_deref().map(|v| format!("Budget: {v}")).unwrap_or_default(),
            m.timezone.as_deref().map(|v| format!("Visitor timezone: {v}")).unwrap_or_default(),
            m.message.as_deref().map(|v| format!("Notes: {v}")).unwrap_or_default(),
        ]
        .into_iter()
        .filter(|s| !s.is_empty() && !s.ends_with(": "))
        .collect::<Vec<_>>()
        .join("\n");

        let exists = sqlx::query("SELECT id FROM meetings WHERE id = ?")
            .bind(&meeting_id)
            .fetch_optional(db.pool())
            .await
            .ok()
            .flatten()
            .is_some();

        let _ = sqlx::query(
            "INSERT INTO meetings (id, title, scheduled_at, duration_minutes, meeting_url, status, notes, created_at)
             VALUES (?, ?, ?, 30, ?, ?, ?, ?)
             ON CONFLICT(id) DO UPDATE SET
               title = excluded.title,
               scheduled_at = excluded.scheduled_at,
               meeting_url = COALESCE(excluded.meeting_url, meetings.meeting_url),
               status = excluded.status,
               notes = excluded.notes",
        )
        .bind(&meeting_id)
        .bind(&title)
        .bind(&scheduled_at)
        .bind(&m.meeting_url)
        .bind(mt_status)
        .bind(&notes)
        .bind(m.created_at.as_deref().unwrap_or(&now))
        .execute(db.pool())
        .await;
        if !exists {
            synced += 1;
        }
    }

    let total: i64 = sqlx::query("SELECT COUNT(*) AS cnt FROM meetings WHERE id LIKE 'web-lead-%'")
        .fetch_one(db.pool())
        .await
        .map(|r| r.get("cnt"))
        .unwrap_or(0);

    let agency = database::AgencyRepo::new(db.clone());
    let _ = agency
        .set_setting(
            SETTINGS_KEY,
            json!({
                "last_sync_at": now,
                "last_error": serde_json::Value::Null,
                "synced_count": total as u64,
            }),
        )
        .await;
    Ok(synced)
}

impl AppServices {
    pub async fn get_website_sync_status(&self) -> DomainResult<WebsiteSyncStatus> {
        let configured = get_secret_nonblocking(&self.secrets, KC_BOOKING_TOKEN)
            .await
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        let stored = self
            .agency_repo
            .get_setting(SETTINGS_KEY)
            .await
            .ok()
            .flatten()
            .unwrap_or_default();
        Ok(WebsiteSyncStatus {
            configured,
            site_url: DEFAULT_SITE_URL.to_string(),
            last_sync_at: stored["last_sync_at"].as_str().map(str::to_string),
            last_error: stored["last_error"].as_str().map(str::to_string),
            synced_count: stored["synced_count"].as_u64().unwrap_or(0),
        })
    }

    pub async fn sync_website_meetings_now(&self) -> DomainResult<u64> {
        match run_website_meeting_sync(&self.db, &self.secrets).await {
            Ok(n) => Ok(n),
            Err(e) => {
                let clean = sanitize_err(&e.to_string());
                let _ = self
                    .agency_repo
                    .set_setting(
                        SETTINGS_KEY,
                        json!({
                            "last_sync_at": now_iso(),
                            "last_error": clean,
                            "synced_count": 0,
                        }),
                    )
                    .await;
                Err(e)
            }
        }
    }

    pub async fn sync_sendpulse_events_now(&self) -> DomainResult<SendPulseEventsSyncResult> {
        match run_sendpulse_events_sync(&self.db, &self.secrets).await {
            Ok(r) => Ok(r),
            Err(e) => {
                let clean = sanitize_err(&e.to_string());
                let _ = self
                    .agency_repo
                    .set_setting(
                        SP_SYNC_SETTINGS_KEY,
                        json!({
                            "last_sync_at": now_iso(),
                            "last_error": clean,
                        }),
                    )
                    .await;
                Err(e)
            }
        }
    }

    pub async fn get_engagement_overview(&self) -> DomainResult<EngagementOverview> {
        get_engagement_overview(&self.db, &self.secrets).await
    }

    pub async fn list_client_engagement(
        &self,
        state_filter: &str,
        limit: usize,
    ) -> DomainResult<Vec<ClientEngagementRow>> {
        list_client_engagement(&self.db, state_filter, limit).await
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SendPulseEventsSyncResult {
    pub fetched: u64,
    pub inserted: u64,
    pub auto_suppressed: u64,
    pub last_remote_id: i64,
    pub synced_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EngagementOverview {
    pub sync_configured: bool,
    pub webhook_endpoint: String,
    pub last_sync_at: Option<String>,
    pub last_error: Option<String>,
    pub total_events: u64,
    pub total_clients_tracked: u64,
    pub sent: u64,
    pub delivered: u64,
    pub opened: u64,
    pub clicked: u64,
    pub replied: u64,
    pub bounced: u64,
    pub soft_bounced: u64,
    pub unsubscribed: u64,
    pub complaints: u64,
    pub interested_count: u64,
    pub engaged_count: u64,
    pub ignoring_count: u64,
    pub dnd_count: u64,
    pub suppressed_count: u64,
    pub open_rate_pct: f64,
    pub click_rate_pct: f64,
    pub reply_rate_pct: f64,
    pub bounce_rate_pct: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientEngagementRow {
    pub contact_id: String,
    pub full_name: String,
    pub job_title: Option<String>,
    pub email: Option<String>,
    pub company_name: String,
    pub country: Option<String>,
    pub state: String,
    pub sent_count: u64,
    pub open_count: u64,
    pub click_count: u64,
    pub reply_count: u64,
    pub bounce_count: u64,
    pub soft_bounce_count: u64,
    pub last_contacted_at: Option<String>,
    pub last_event_type: Option<String>,
    pub last_event_at: Option<String>,
    pub what_they_want: Option<String>,
    pub budget: Option<String>,
    pub do_not_disturb: bool,
    pub dnd_reason: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct RemoteSendPulseEvent {
    id: i64,
    #[serde(default)]
    received_at: Option<String>,
    #[serde(default)]
    event_type: String,
    #[serde(default)]
    email: String,
    #[serde(default)]
    subject: Option<String>,
    #[serde(default)]
    message_id: Option<String>,
    #[serde(default)]
    raw_json: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct RemoteSendPulseEventsResp {
    #[serde(default)]
    events: Vec<RemoteSendPulseEvent>,
}

fn pct(num: u64, denom: u64) -> f64 {
    if denom == 0 {
        0.0
    } else {
        ((num as f64 / denom as f64) * 1000.0).round() / 10.0
    }
}

fn extract_note_field(notes: &str, prefix: &str) -> Option<String> {
    notes.lines().find_map(|line| {
        line.strip_prefix(prefix)
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_string)
    })
}

fn is_within_days(iso_ts: &str, days: i64) -> bool {
    let trimmed = iso_ts.trim();
    let parsed = chrono::DateTime::parse_from_rfc3339(trimmed)
        .map(|dt| dt.with_timezone(&chrono::Utc))
        .or_else(|_| {
            chrono::NaiveDateTime::parse_from_str(trimmed, "%Y-%m-%d %H:%M:%S")
                .map(|ndt| ndt.and_utc())
        })
        .or_else(|_| {
            chrono::NaiveDateTime::parse_from_str(trimmed, "%Y-%m-%dT%H:%M:%S")
                .map(|ndt| ndt.and_utc())
        });
    match parsed {
        Ok(dt) => chrono::Utc::now().signed_duration_since(dt).num_seconds() < days * 86_400,
        Err(_) => false,
    }
}

fn max_opt_ts(a: &mut Option<String>, b: Option<&str>) {
    let Some(candidate) = b.map(str::trim).filter(|s| !s.is_empty()) else {
        return;
    };
    if a.as_deref().is_none_or(|cur| candidate > cur) {
        *a = Some(candidate.to_string());
    }
}

pub async fn run_sendpulse_events_sync(
    db: &Database,
    secrets: &Arc<dyn SecretStore>,
) -> DomainResult<SendPulseEventsSyncResult> {
    let token = get_secret_nonblocking(secrets, KC_BOOKING_TOKEN)
        .await
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| {
            DomainError::Security("website sync token not configured in Keychain".into())
        })?;
    let agency = database::AgencyRepo::new(db.clone());
    let cursor = agency
        .get_setting(SP_CURSOR_KEY)
        .await
        .ok()
        .flatten()
        .and_then(|v| v.as_i64())
        .unwrap_or(0)
        .max(0);

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| DomainError::Provider(e.to_string()))?;
    let url = format!("{DEFAULT_SITE_URL}/api/sendpulse-events?since_id={cursor}");
    let resp = client
        .get(&url)
        .bearer_auth(token.trim())
        .send()
        .await
        .map_err(|e| DomainError::Provider(format!("sendpulse events sync failed: {e}")))?;
    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(DomainError::Provider(format!(
            "website /api/sendpulse-events HTTP {status}: {}",
            sanitize_err(&body)
        )));
    }
    let parsed: RemoteSendPulseEventsResp = resp
        .json()
        .await
        .map_err(|e| DomainError::Provider(format!("invalid sendpulse events JSON: {e}")))?;

    let now = now_iso();
    let fetched = parsed.events.len() as u64;
    let mut inserted = 0u64;
    let mut auto_suppressed = 0u64;
    let mut max_id = cursor;

    for ev in parsed.events {
        if ev.id > max_id {
            max_id = ev.id;
        }
        let email_norm = ev.email.trim().to_lowercase();
        if email_norm.is_empty() || !email_norm.contains('@') {
            continue;
        }
        let ev_type = ev.event_type.trim().to_lowercase();
        let event_time = ev
            .received_at
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&now)
            .to_string();

        let contact_id: Option<String> = sqlx::query(
            "SELECT id FROM contacts WHERE LOWER(TRIM(email)) = ? LIMIT 1",
        )
        .bind(&email_norm)
        .fetch_optional(db.pool())
        .await
        .ok()
        .flatten()
        .map(|r| r.get("id"));

        let outbound_id: Option<String> = if let Some(mid) = ev.message_id.as_deref() {
            sqlx::query("SELECT id FROM outbound_messages WHERE provider_message_id = ? LIMIT 1")
                .bind(mid)
                .fetch_optional(db.pool())
                .await
                .ok()
                .flatten()
                .map(|r| r.get("id"))
        } else {
            None
        };

        let meta = json!({
            "remote_id": ev.id,
            "email": email_norm,
            "subject": ev.subject,
            "provider_message_id": ev.message_id,
            "raw": ev.raw_json,
        })
        .to_string();

        let res = sqlx::query(
            "INSERT INTO email_events (id, message_id, event_type, event_time, metadata_json, contact_id, email_normalized, remote_id)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(remote_id) WHERE remote_id IS NOT NULL DO NOTHING",
        )
        .bind(new_id())
        .bind(outbound_id)
        .bind(&ev_type)
        .bind(&event_time)
        .bind(&meta)
        .bind(contact_id)
        .bind(&email_norm)
        .bind(ev.id)
        .execute(db.pool())
        .await;

        if let Ok(done) = res {
            if done.rows_affected() > 0 {
                inserted += 1;
            }
        }

        // Auto-suppress unsubscribes, spam complaints, and hard bounces immediately.
        if matches!(ev_type.as_str(), "unsubscribe" | "complaint" | "bounced") {
            let reason = match ev_type.as_str() {
                "unsubscribe" => "Unsubscribed via SendPulse webhook",
                "complaint" => "Spam complaint via SendPulse webhook",
                _ => "Hard bounce via SendPulse webhook",
            };
            let sup_res = sqlx::query(
                "INSERT INTO suppressions (id, email_normalized, reason, source, created_at)
                 VALUES (?, ?, ?, 'sendpulse_webhook', ?)
                 ON CONFLICT(email_normalized) DO NOTHING",
            )
            .bind(new_id())
            .bind(&email_norm)
            .bind(reason)
            .bind(&now)
            .execute(db.pool())
            .await;
            if let Ok(done) = sup_res {
                if done.rows_affected() > 0 {
                    auto_suppressed += 1;
                }
            }
        }
    }

    let _ = agency.set_setting(SP_CURSOR_KEY, json!(max_id)).await;
    let total_events: i64 = sqlx::query("SELECT COUNT(*) AS cnt FROM email_events")
        .fetch_one(db.pool())
        .await
        .map(|r| r.get("cnt"))
        .unwrap_or(0);
    let _ = agency
        .set_setting(
            SP_SYNC_SETTINGS_KEY,
            json!({
                "last_sync_at": now,
                "last_error": serde_json::Value::Null,
                "total_events": total_events as u64,
                "last_remote_id": max_id,
            }),
        )
        .await;

    Ok(SendPulseEventsSyncResult {
        fetched,
        inserted,
        auto_suppressed,
        last_remote_id: max_id,
        synced_at: now,
    })
}

#[derive(Debug, Clone, Deserialize)]
struct RemoteInboundReply {
    id: i64,
    #[serde(default)]
    received_at: Option<String>,
    #[serde(default)]
    from_email: String,
    #[serde(default)]
    to_email: Option<String>,
    #[serde(default)]
    subject: Option<String>,
    #[serde(default)]
    body_text: Option<String>,
    #[serde(default)]
    message_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct RemoteInboundRepliesResp {
    #[serde(default)]
    replies: Vec<RemoteInboundReply>,
}

pub async fn run_inbound_replies_sync(
    db: &Database,
    secrets: &Arc<dyn SecretStore>,
) -> DomainResult<u64> {
    let token = get_secret_nonblocking(secrets, KC_BOOKING_TOKEN)
        .await
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| {
            DomainError::Security("website sync token not configured in Keychain".into())
        })?;
    let agency = database::AgencyRepo::new(db.clone());
    let cursor = agency
        .get_setting(REPLIES_CURSOR_KEY)
        .await
        .ok()
        .flatten()
        .and_then(|v| v.as_i64())
        .unwrap_or(0)
        .max(0);

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| DomainError::Provider(e.to_string()))?;
    let url = format!("{DEFAULT_SITE_URL}/api/inbound-replies?since_id={cursor}");
    let resp = client
        .get(&url)
        .bearer_auth(token.trim())
        .send()
        .await
        .map_err(|e| DomainError::Provider(format!("inbound replies sync failed: {e}")))?;
    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(DomainError::Provider(format!(
            "website /api/inbound-replies HTTP {status}: {}",
            sanitize_err(&body)
        )));
    }
    let parsed: RemoteInboundRepliesResp = resp
        .json()
        .await
        .map_err(|e| DomainError::Provider(format!("invalid inbound replies JSON: {e}")))?;

    let em_repo = database::EmailRepo::new(db.clone());
    let inbox_svc = inbox_engine::InboxService::new(db.clone());
    let now = now_iso();
    let mut ingested = 0u64;
    let mut max_id = cursor;

    for rep in parsed.replies {
        if rep.id > max_id {
            max_id = rep.id;
        }
        let sender = rep.from_email.trim().to_lowercase();
        if !sender.contains('@') {
            continue;
        }
        let provider_msg_id = rep
            .message_id
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("cf-reply-{}", rep.id));
        let received_at = rep
            .received_at
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&now)
            .to_string();
        let contact_id = em_repo.find_contact_id_by_email(&sender).await.ok().flatten();
        let thread_id = format!("cf-thread-{}", contact_id.as_deref().unwrap_or(&sender));
        let th = domain::EmailThread {
            id: thread_id.clone(),
            contact_id,
            provider_thread_id: Some(provider_msg_id.clone()),
            subject: rep.subject.clone(),
            last_message_at: Some(received_at.clone()),
            status: "open".into(),
        };
        let inbound = domain::InboundMessage {
            id: new_id(),
            thread_id,
            provider_message_id: provider_msg_id,
            sender: Some(sender),
            recipient: rep.to_email.or_else(|| Some("hello@cogwright.online".into())),
            subject: rep.subject,
            body_text: rep.body_text,
            body_html: None,
            received_at,
            classification: None,
            classification_confidence: None,
            requires_review: true,
        };
        if inbox_svc.ingest_reply(&th, inbound).await.is_ok() {
            ingested += 1;
        }
    }

    let _ = agency.set_setting(REPLIES_CURSOR_KEY, json!(max_id)).await;
    let _ = agency
        .set_setting(
            REPLIES_SYNC_SETTINGS_KEY,
            json!({
                "last_sync_at": now,
                "last_error": serde_json::Value::Null,
                "last_remote_id": max_id,
                "ingested_this_cycle": ingested,
            }),
        )
        .await;
    Ok(ingested)
}

#[derive(Default)]
struct ContactAgg {
    contact_id: String,
    full_name: String,
    job_title: Option<String>,
    email: Option<String>,
    company_name: String,
    country: Option<String>,
    sent: u64,
    delivered: u64,
    opened: u64,
    clicked: u64,
    replied: u64,
    positive_reply: bool,
    bounced: u64,
    soft_bounced: u64,
    unsubscribed: bool,
    complained: bool,
    suppressed: bool,
    has_meeting: bool,
    advanced_deal: bool,
    last_contacted_at: Option<String>,
    last_event_type: Option<String>,
    last_event_at: Option<String>,
    what_they_want: Option<String>,
    budget: Option<String>,
}

async fn build_engagement_rows(db: &Database) -> DomainResult<(Vec<ClientEngagementRow>, u64, u64, u64, u64, u64, u64, u64, u64, u64)> {
    let mut by_id: HashMap<String, ContactAgg> = HashMap::new();
    let mut email_to_id: HashMap<String, String> = HashMap::new();

    let contact_rows = sqlx::query(
        "SELECT c.id, COALESCE(NULLIF(TRIM(c.full_name), ''), TRIM(COALESCE(c.first_name,'') || ' ' || COALESCE(c.last_name,'')), c.email, 'Contact') AS full_name,
                c.job_title, c.email, c.country, COALESCE(co.name, 'Unknown') AS company_name
         FROM contacts c
         LEFT JOIN companies co ON co.id = c.company_id",
    )
    .fetch_all(db.pool())
    .await
    .map_err(|e| DomainError::Storage(e.to_string()))?;

    for r in contact_rows {
        let id: String = r.get("id");
        let email: Option<String> = r.get("email");
        if let Some(em) = email.as_deref().map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()) {
            email_to_id.insert(em, id.clone());
        }
        by_id.insert(
            id.clone(),
            ContactAgg {
                contact_id: id,
                full_name: r.get("full_name"),
                job_title: r.get("job_title"),
                email,
                company_name: r.get("company_name"),
                country: r.get("country"),
                ..Default::default()
            },
        );
    }

    // Suppressions
    let sup_rows = sqlx::query("SELECT email_normalized FROM suppressions")
        .fetch_all(db.pool())
        .await
        .unwrap_or_default();
    let sup_set: HashSet<String> = sup_rows
        .into_iter()
        .map(|r| r.get::<String, _>("email_normalized").trim().to_lowercase())
        .collect();
    for (em, cid) in &email_to_id {
        if sup_set.contains(em) {
            if let Some(agg) = by_id.get_mut(cid) {
                agg.suppressed = true;
            }
        }
    }

    // Local outbound sends
    let out_rows = sqlx::query(
        "SELECT contact_id, sent_at, created_at FROM outbound_messages WHERE status IN ('sent', 'queued', 'sending')",
    )
    .fetch_all(db.pool())
    .await
    .unwrap_or_default();
    let mut tot_sent = 0u64;
    for r in out_rows {
        let cid: String = r.get("contact_id");
        let ts: Option<String> = r.get::<Option<String>, _>("sent_at").or_else(|| r.get("created_at"));
        if let Some(agg) = by_id.get_mut(&cid) {
            agg.sent += 1;
            tot_sent += 1;
            max_opt_ts(&mut agg.last_contacted_at, ts.as_deref());
            if agg.last_event_at.as_deref().is_none_or(|cur| ts.as_deref().unwrap_or("") > cur) {
                agg.last_event_type = Some("sent".into());
                agg.last_event_at = ts;
            }
        }
    }

    // SendPulse & email_events
    let ev_rows = sqlx::query(
        "SELECT contact_id, email_normalized, event_type, event_time FROM email_events ORDER BY event_time ASC",
    )
    .fetch_all(db.pool())
    .await
    .unwrap_or_default();
    let (mut tot_deliv, mut tot_open, mut tot_click, mut tot_bounce, mut tot_soft, mut tot_unsub, mut tot_comp) =
        (0u64, 0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
    let mut ev_sent = 0u64;
    for r in ev_rows {
        let ev_type = r.get::<String, _>("event_type").trim().to_lowercase();
        let ev_time: String = r.get("event_time");
        let cid: Option<String> = r.get::<Option<String>, _>("contact_id").or_else(|| {
            r.get::<Option<String>, _>("email_normalized")
                .and_then(|em| email_to_id.get(&em.trim().to_lowercase()).cloned())
        });
        match ev_type.as_str() {
            "sent" => ev_sent += 1,
            "delivered" => tot_deliv += 1,
            "opened" => tot_open += 1,
            "clicked" => tot_click += 1,
            "bounced" => tot_bounce += 1,
            "soft_bounce" => tot_soft += 1,
            "unsubscribe" => tot_unsub += 1,
            "complaint" => tot_comp += 1,
            _ => {}
        }
        if let Some(id) = cid {
            if let Some(agg) = by_id.get_mut(&id) {
                match ev_type.as_str() {
                    "sent" => {
                        if agg.sent == 0 {
                            agg.sent += 1;
                        }
                        max_opt_ts(&mut agg.last_contacted_at, Some(&ev_time));
                    }
                    "delivered" => agg.delivered += 1,
                    "opened" => agg.opened += 1,
                    "clicked" => agg.clicked += 1,
                    "bounced" => agg.bounced += 1,
                    "soft_bounce" => agg.soft_bounced += 1,
                    "unsubscribe" => agg.unsubscribed = true,
                    "complaint" => agg.complained = true,
                    _ => {}
                }
                if agg.last_event_at.as_deref().is_none_or(|cur| ev_time.as_str() > cur) {
                    agg.last_event_type = Some(ev_type);
                    agg.last_event_at = Some(ev_time);
                }
            }
        }
    }
    if ev_sent > tot_sent {
        tot_sent = ev_sent;
    }

    // Inbound replies
    let reply_rows = sqlx::query(
        "SELECT t.contact_id, m.sender, m.classification, m.received_at
         FROM inbound_messages m
         JOIN email_threads t ON t.id = m.thread_id",
    )
    .fetch_all(db.pool())
    .await
    .unwrap_or_default();
    let mut tot_reply = 0u64;
    for r in reply_rows {
        tot_reply += 1;
        let cid: Option<String> = r.get::<Option<String>, _>("contact_id").or_else(|| {
            r.get::<Option<String>, _>("sender")
                .map(|s| s.trim().to_lowercase())
                .and_then(|s| {
                    email_to_id.get(&s).cloned().or_else(|| {
                        email_to_id
                            .iter()
                            .find(|(em, _)| s.contains(em.as_str()))
                            .map(|(_, id)| id.clone())
                    })
                })
        });
        let class: String = r.get::<Option<String>, _>("classification").unwrap_or_default().to_lowercase();
        let recv_at: String = r.get("received_at");
        if let Some(id) = cid {
            if let Some(agg) = by_id.get_mut(&id) {
                agg.replied += 1;
                if class.contains("interest") || class.contains("positive") || class.contains("book") || class.contains("meeting") {
                    agg.positive_reply = true;
                }
                if agg.last_event_at.as_deref().is_none_or(|cur| recv_at.as_str() > cur) {
                    agg.last_event_type = Some("replied".into());
                    agg.last_event_at = Some(recv_at);
                }
            }
        }
    }

    // Meetings (what they want & budget from Cogwright website bookings too)
    let mt_rows = sqlx::query("SELECT contact_id, notes, status, scheduled_at FROM meetings")
        .fetch_all(db.pool())
        .await
        .unwrap_or_default();
    for r in mt_rows {
        let status: String = r.get("status");
        if status == "cancelled" {
            continue;
        }
        let notes: String = r.get::<Option<String>, _>("notes").unwrap_or_default();
        let sched: String = r.get("scheduled_at");
        let cid: Option<String> = r.get::<Option<String>, _>("contact_id").or_else(|| {
            extract_note_field(&notes, "Email:")
                .map(|e| e.to_lowercase())
                .and_then(|e| email_to_id.get(&e).cloned())
        });
        if let Some(id) = cid {
            if let Some(agg) = by_id.get_mut(&id) {
                agg.has_meeting = true;
                if agg.budget.is_none() {
                    agg.budget = extract_note_field(&notes, "Budget:");
                }
                if agg.what_they_want.is_none() {
                    agg.what_they_want = extract_note_field(&notes, "Notes:");
                }
                if agg.last_event_at.as_deref().is_none_or(|cur| sched.as_str() > cur) {
                    agg.last_event_type = Some("meeting_booked".into());
                    agg.last_event_at = Some(sched);
                }
            }
        }
    }

    // Deals (budget & advanced stage)
    let deal_rows = sqlx::query("SELECT contact_id, stage, value_usd, title FROM deals WHERE contact_id IS NOT NULL")
        .fetch_all(db.pool())
        .await
        .unwrap_or_default();
    for r in deal_rows {
        let cid: String = r.get("contact_id");
        let stage: String = r.get("stage");
        let value: Option<f64> = r.get("value_usd");
        let title: String = r.get("title");
        if let Some(agg) = by_id.get_mut(&cid) {
            if !matches!(stage.as_str(), "new_lead" | "closed_lost") {
                agg.advanced_deal = true;
            }
            if agg.budget.is_none() {
                if let Some(v) = value {
                    if v > 0.0 {
                        agg.budget = Some(format!("${:.0}", v));
                    }
                }
            }
            if agg.what_they_want.is_none() {
                agg.what_they_want = Some(title);
            }
        }
    }

    // Opportunities (what they want & estimated value) by company
    let opp_rows = sqlx::query(
        "SELECT c.id AS contact_id, o.title, o.estimated_value
         FROM contacts c
         JOIN opportunities o ON o.company_id = c.company_id
         WHERE o.status IN ('approved', 'qualified', 'identified')
         ORDER BY o.relevance_score DESC",
    )
    .fetch_all(db.pool())
    .await
    .unwrap_or_default();
    for r in opp_rows {
        let cid: String = r.get("contact_id");
        if let Some(agg) = by_id.get_mut(&cid) {
            if agg.what_they_want.is_none() {
                agg.what_they_want = Some(r.get::<String, _>("title"));
            }
            if agg.budget.is_none() {
                agg.budget = r.get::<Option<String>, _>("estimated_value");
            }
        }
    }

    let mut rows: Vec<ClientEngagementRow> = by_id
        .into_values()
        .map(|agg| {
            let is_bad = agg.suppressed || agg.unsubscribed || agg.complained || agg.bounced > 0;
            let state = if is_bad {
                "UNSUBSCRIBED / BOUNCED"
            } else if agg.has_meeting || agg.positive_reply || agg.advanced_deal {
                "BOOKED / INTERESTED"
            } else if agg.replied > 0 {
                "REPLIED"
            } else if agg.opened > 0 || agg.clicked > 0 {
                "ENGAGED"
            } else if agg.sent > 0 || agg.delivered > 0 {
                "CONTACTED — NO REPLY"
            } else {
                "NOT CONTACTED"
            };
            let (dnd, dnd_reason) = if is_bad {
                (true, Some("Unsubscribed / bounced".to_string()))
            } else if agg.replied == 0 && agg.sent as i64 >= DND_MAX_UNANSWERED_SENDS {
                (true, Some(format!("{}+ emails, no reply", DND_MAX_UNANSWERED_SENDS)))
            } else if agg.replied == 0
                && agg
                    .last_contacted_at
                    .as_deref()
                    .is_some_and(|ts| is_within_days(ts, DND_COOLDOWN_DAYS))
            {
                (true, Some(format!("Cooldown (< {}d ago)", DND_COOLDOWN_DAYS)))
            } else {
                (false, None)
            };
            ClientEngagementRow {
                contact_id: agg.contact_id,
                full_name: agg.full_name,
                job_title: agg.job_title,
                email: agg.email,
                company_name: agg.company_name,
                country: agg.country,
                state: state.to_string(),
                sent_count: agg.sent,
                open_count: agg.opened,
                click_count: agg.clicked,
                reply_count: agg.replied,
                bounce_count: agg.bounced,
                soft_bounce_count: agg.soft_bounced,
                last_contacted_at: agg.last_contacted_at,
                last_event_type: agg.last_event_type,
                last_event_at: agg.last_event_at,
                what_they_want: agg.what_they_want,
                budget: agg.budget,
                do_not_disturb: dnd,
                dnd_reason,
            }
        })
        .collect();

    rows.sort_by(|a, b| {
        let rank = |s: &str| match s {
            "BOOKED / INTERESTED" => 0,
            "REPLIED" => 1,
            "ENGAGED" => 2,
            "CONTACTED — NO REPLY" => 3,
            "UNSUBSCRIBED / BOUNCED" => 4,
            _ => 5,
        };
        rank(&a.state)
            .cmp(&rank(&b.state))
            .then_with(|| b.last_event_at.cmp(&a.last_event_at))
            .then_with(|| b.open_count.cmp(&a.open_count))
    });

    Ok((rows, tot_sent, tot_deliv, tot_open, tot_click, tot_reply, tot_bounce, tot_soft, tot_unsub, tot_comp))
}

pub async fn get_engagement_overview(
    db: &Database,
    secrets: &Arc<dyn SecretStore>,
) -> DomainResult<EngagementOverview> {
    let sync_configured = get_secret_nonblocking(secrets, KC_BOOKING_TOKEN)
        .await
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    let agency = database::AgencyRepo::new(db.clone());
    let stored = agency
        .get_setting(SP_SYNC_SETTINGS_KEY)
        .await
        .ok()
        .flatten()
        .unwrap_or_default();
    let total_events: i64 = sqlx::query("SELECT COUNT(*) AS cnt FROM email_events")
        .fetch_one(db.pool())
        .await
        .map(|r| r.get("cnt"))
        .unwrap_or(0);

    let (rows, sent, delivered, opened, clicked, replied, bounced, soft_bounced, unsubscribed, complaints) =
        build_engagement_rows(db).await?;
    let active_rows: Vec<&ClientEngagementRow> =
        rows.iter().filter(|r| r.state != "NOT CONTACTED").collect();
    let interested_count = active_rows.iter().filter(|r| r.state == "BOOKED / INTERESTED" || r.state == "REPLIED").count() as u64;
    let engaged_count = active_rows.iter().filter(|r| r.state == "ENGAGED").count() as u64;
    let ignoring_count = active_rows.iter().filter(|r| r.state == "CONTACTED — NO REPLY").count() as u64;
    let suppressed_count = active_rows.iter().filter(|r| r.state == "UNSUBSCRIBED / BOUNCED").count() as u64;
    let dnd_count = active_rows.iter().filter(|r| r.do_not_disturb).count() as u64;

    let rate_base = delivered.max(sent);
    Ok(EngagementOverview {
        sync_configured,
        webhook_endpoint: format!("{DEFAULT_SITE_URL}/api/sendpulse-webhook?token=<Keychain>"),
        last_sync_at: stored["last_sync_at"].as_str().map(str::to_string),
        last_error: stored["last_error"].as_str().map(str::to_string),
        total_events: total_events as u64,
        total_clients_tracked: active_rows.len() as u64,
        sent,
        delivered,
        opened,
        clicked,
        replied,
        bounced,
        soft_bounced,
        unsubscribed,
        complaints,
        interested_count,
        engaged_count,
        ignoring_count,
        dnd_count,
        suppressed_count,
        open_rate_pct: pct(opened, rate_base),
        click_rate_pct: pct(clicked, rate_base),
        reply_rate_pct: pct(replied, rate_base),
        bounce_rate_pct: pct(bounced, sent.max(delivered)),
    })
}

pub async fn list_client_engagement(
    db: &Database,
    state_filter: &str,
    limit: usize,
) -> DomainResult<Vec<ClientEngagementRow>> {
    let (rows, ..) = build_engagement_rows(db).await?;
    let filter = state_filter.trim().to_lowercase();
    let filtered = rows.into_iter().filter(|r| match filter.as_str() {
        "interested" => r.state == "BOOKED / INTERESTED",
        "replied" => r.state == "REPLIED",
        "engaged" => r.state == "ENGAGED",
        "ignoring" => r.state == "CONTACTED — NO REPLY",
        "dnd" => r.do_not_disturb,
        "suppressed" => r.state == "UNSUBSCRIBED / BOUNCED",
        "not_contacted" => r.state == "NOT CONTACTED",
        "active" => r.state != "NOT CONTACTED",
        _ => true,
    });
    Ok(filtered.take(limit.clamp(1, 1000)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn engagement_tracks_states_budget_and_dnd_guard() {
        let db = Database::open_in_memory().await.unwrap();
        let now = now_iso();
        sqlx::query("INSERT INTO companies (id, name, normalized_name, created_at, updated_at) VALUES ('co1', 'Acme', 'acme', ?, ?)")
            .bind(&now)
            .bind(&now)
            .execute(db.pool())
            .await
            .unwrap();
        sqlx::query("INSERT INTO contacts (id, company_id, full_name, email, created_at, updated_at) VALUES ('c1', 'co1', 'Ada Lovelace', 'ada@acme.test', ?, ?), ('c2', 'co1', 'Alan Turing', 'alan@acme.test', ?, ?), ('c3', 'co1', 'Grace Hopper', 'grace@acme.test', ?, ?)")
            .bind(&now).bind(&now).bind(&now).bind(&now).bind(&now).bind(&now)
            .execute(db.pool()).await.unwrap();
        sqlx::query("INSERT INTO meetings (id, title, scheduled_at, duration_minutes, status, notes, created_at) VALUES ('web-lead-1', 'Call: Ada', ?, 30, 'scheduled', 'Email: ada@acme.test\nBudget: $10k-25k\nNotes: Needs AI triage agent', ?)")
            .bind(&now).bind(&now)
            .execute(db.pool()).await.unwrap();
        sqlx::query("INSERT INTO email_events (id, event_type, event_time, contact_id, email_normalized, remote_id) VALUES ('e1', 'sent', ?, 'c2', 'alan@acme.test', 1), ('e2', 'unsubscribe', ?, 'c3', 'grace@acme.test', 2)")
            .bind(&now).bind(&now)
            .execute(db.pool()).await.unwrap();

        let (rows, sent, ..) = build_engagement_rows(&db).await.unwrap();
        assert_eq!(sent, 1);
        let ada = rows.iter().find(|r| r.contact_id == "c1").unwrap();
        assert_eq!(ada.state, "BOOKED / INTERESTED");
        assert_eq!(ada.budget.as_deref(), Some("$10k-25k"));
        assert_eq!(ada.what_they_want.as_deref(), Some("Needs AI triage agent"));

        let alan = rows.iter().find(|r| r.contact_id == "c2").unwrap();
        assert_eq!(alan.state, "CONTACTED — NO REPLY");
        assert!(alan.do_not_disturb);

        let grace = rows.iter().find(|r| r.contact_id == "c3").unwrap();
        assert_eq!(grace.state, "UNSUBSCRIBED / BOUNCED");
        assert!(grace.do_not_disturb);
    }
}

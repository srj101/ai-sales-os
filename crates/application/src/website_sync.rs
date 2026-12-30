use crate::{get_secret_nonblocking, AppServices};
use database::Database;
use domain::{now_iso, DomainError, DomainResult, SecretStore};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::Row;
use std::sync::Arc;
use std::time::Duration;

const KC_BOOKING_TOKEN: &str = "website/booking-sync-token";
const SETTINGS_KEY: &str = "website_sync_status";
const DEFAULT_SITE_URL: &str = "https://cogwright.online";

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
            _ => "scheduled",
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
}

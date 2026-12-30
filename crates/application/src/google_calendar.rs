use crate::{get_secret_nonblocking, AppServices};
use database::Database;
use domain::{new_id, DomainError, DomainResult, SecretStore};
use email_engine::{
    exchange_auth_code, generate_gmail_pkce, open_browser_url, parse_oauth_callback_request,
    refresh_access_token,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::Row;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const KC_GCAL_OAUTH: &str = "google/calendar-oauth";
const KC_GOOGLE_OAUTH_CLIENT: &str = "google/oauth-client";
const GCAL_SCOPE: &str = "https://www.googleapis.com/auth/calendar.events";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GoogleOAuthConfigStatus {
    pub configured: bool,
    pub client_id_preview: Option<String>,
    pub has_secret: bool,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredGoogleOAuthClient {
    pub client_id: String,
    pub client_secret: Option<String>,
}

fn mask_client_id(cid: &str) -> String {
    let t = cid.trim();
    if t.len() <= 16 {
        t.to_string()
    } else {
        format!("{}…{}", &t[..8], &t[t.len() - 18..])
    }
}

/// Loads the single shared Google Cloud OAuth Desktop credential from Keychain,
/// automatically falling back to an existing `google/calendar-oauth` entry so users
/// never have to re-enter credentials they already saved.
pub async fn load_shared_google_oauth(
    secrets: &Arc<dyn SecretStore>,
) -> Option<(StoredGoogleOAuthClient, &'static str)> {
    if let Some(raw) = get_secret_nonblocking(secrets, KC_GOOGLE_OAUTH_CLIENT).await {
        if let Ok(parsed) = serde_json::from_str::<StoredGoogleOAuthClient>(&raw) {
            if !parsed.client_id.trim().is_empty() {
                return Some((parsed, "settings"));
            }
        }
    }
    if let Some(raw) = get_secret_nonblocking(secrets, KC_GCAL_OAUTH).await {
        if let Ok(parsed) = serde_json::from_str::<StoredGcalOAuth>(&raw) {
            if !parsed.client_id.trim().is_empty() {
                return Some((
                    StoredGoogleOAuthClient {
                        client_id: parsed.client_id,
                        client_secret: parsed.client_secret,
                    },
                    "calendar",
                ));
            }
        }
    }
    None
}

pub async fn get_google_oauth_config(secrets: &Arc<dyn SecretStore>) -> GoogleOAuthConfigStatus {
    match load_shared_google_oauth(secrets).await {
        Some((creds, src)) => GoogleOAuthConfigStatus {
            configured: true,
            client_id_preview: Some(mask_client_id(&creds.client_id)),
            has_secret: creds
                .client_secret
                .as_deref()
                .is_some_and(|s| !s.trim().is_empty()),
            source: src.to_string(),
        },
        None => GoogleOAuthConfigStatus {
            configured: false,
            client_id_preview: None,
            has_secret: false,
            source: "none".to_string(),
        },
    }
}

pub async fn save_google_oauth_config(
    secrets: &Arc<dyn SecretStore>,
    client_id: String,
    client_secret: Option<String>,
) -> DomainResult<GoogleOAuthConfigStatus> {
    let cid = client_id.trim().to_string();
    if cid.is_empty() {
        return Err(DomainError::Validation(
            "Google OAuth Client ID is required".into(),
        ));
    }
    let existing_secret = load_shared_google_oauth(secrets)
        .await
        .and_then(|(c, _)| c.client_secret);
    let clean_secret = client_secret
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or(existing_secret);
    let payload = StoredGoogleOAuthClient {
        client_id: cid,
        client_secret: clean_secret,
    };
    secrets.set_secret(
        KC_GOOGLE_OAUTH_CLIENT,
        &serde_json::to_string(&payload).unwrap_or_default(),
    )?;
    Ok(get_google_oauth_config(secrets).await)
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GoogleCalendarStatus {
    pub connected: bool,
    pub calendar_email: Option<String>,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StoredGcalOAuth {
    client_id: String,
    client_secret: Option<String>,
    refresh_token: String,
    calendar_email: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfirmedMeetResult {
    pub meeting_id: String,
    pub status: String,
    pub meet_url: Option<String>,
    pub calendar_event_id: Option<String>,
    pub attendee_email: Option<String>,
    pub invites_sent: bool,
    pub note: String,
}

fn replace_oauth_scope(auth_url: &str, scope: &str) -> String {
    let encoded = scope
        .replace(':', "%3A")
        .replace('/', "%2F")
        .replace(' ', "%20");
    if let Some((base, query)) = auth_url.split_once('?') {
        let pairs: Vec<String> = query
            .split('&')
            .map(|p| {
                if p.starts_with("scope=") {
                    format!("scope={encoded}")
                } else {
                    p.to_string()
                }
            })
            .collect();
        format!("{base}?{}", pairs.join("&"))
    } else {
        auth_url.to_string()
    }
}

fn extract_email_from_notes(notes: &str) -> Option<String> {
    notes.lines().find_map(|line| {
        line.strip_prefix("Email:")
            .map(str::trim)
            .filter(|e| e.contains('@'))
            .map(str::to_string)
    })
}

fn parse_rfc3339_utc(raw: &str) -> Option<chrono::DateTime<chrono::Utc>> {
    let trimmed = raw.trim();
    chrono::DateTime::parse_from_rfc3339(trimmed)
        .map(|dt| dt.with_timezone(&chrono::Utc))
        .or_else(|_| {
            chrono::NaiveDateTime::parse_from_str(trimmed, "%Y-%m-%dT%H:%M")
                .map(|ndt| ndt.and_utc())
        })
        .or_else(|_| {
            chrono::NaiveDateTime::parse_from_str(trimmed, "%Y-%m-%d %H:%M:%S")
                .map(|ndt| ndt.and_utc())
        })
        .ok()
}

pub async fn get_google_calendar_status(secrets: &Arc<dyn SecretStore>) -> GoogleCalendarStatus {
    let Some(raw) = get_secret_nonblocking(secrets, KC_GCAL_OAUTH).await else {
        return GoogleCalendarStatus {
            connected: false,
            calendar_email: None,
            note: "Connect Google Calendar OAuth to auto-create Meet rooms and send invites/reminders (sendUpdates=all).".into(),
        };
    };
    match serde_json::from_str::<StoredGcalOAuth>(&raw) {
        Ok(stored) if !stored.refresh_token.trim().is_empty() => GoogleCalendarStatus {
            connected: true,
            calendar_email: stored.calendar_email,
            note: "Google Calendar connected — confirmed meetings auto-create Google Meet links & email reminders.".into(),
        },
        _ => GoogleCalendarStatus {
            connected: false,
            calendar_email: None,
            note: "Stored Google Calendar credential is incomplete — please reconnect.".into(),
        },
    }
}

pub fn disconnect_google_calendar(secrets: &Arc<dyn SecretStore>) -> DomainResult<()> {
    let _ = secrets.delete_secret(KC_GCAL_OAUTH);
    Ok(())
}

/// Interactive browser OAuth 2.0 PKCE flow requesting `calendar.events` scope only.
/// Reuses the shared `google/oauth-client` credential from Settings when `client_id` is omitted.
pub async fn connect_google_calendar_browser(
    secrets: &Arc<dyn SecretStore>,
    client_id: Option<String>,
    client_secret: Option<String>,
    login_hint: Option<String>,
) -> DomainResult<GoogleCalendarStatus> {
    let shared = load_shared_google_oauth(secrets).await.map(|(c, _)| c);
    let cid = client_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| shared.as_ref().map(|c| c.client_id.clone()))
        .ok_or_else(|| {
            DomainError::Validation(
                "Configure Google Cloud OAuth once in Settings → Google Cloud OAuth first.".into(),
            )
        })?;
    let clean_secret = client_secret
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| shared.and_then(|c| c.client_secret));
    // Persist as the single shared Google OAuth credential for both Gmail & Calendar.
    let _ = save_google_oauth_config(secrets, cid.clone(), clean_secret.clone()).await;

    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|e| DomainError::Provider(format!("loopback bind failed: {e}")))?;
    let port = listener
        .local_addr()
        .map_err(|e| DomainError::Provider(e.to_string()))?
        .port();
    let redirect_uri = format!("http://127.0.0.1:{port}/callback");
    let pkce = generate_gmail_pkce(&cid, &redirect_uri, login_hint.as_deref())?;
    let auth_url = replace_oauth_scope(&pkce.auth_url, GCAL_SCOPE);

    open_browser_url(&auth_url)?;

    let (mut stream, _) = tokio::time::timeout(Duration::from_secs(180), listener.accept())
        .await
        .map_err(|_| DomainError::Provider("Google Calendar OAuth timed out after 3 minutes".into()))?
        .map_err(|e| DomainError::Provider(format!("OAuth callback accept error: {e}")))?;
    let mut buf = [0u8; 4096];
    let n = stream
        .read(&mut buf)
        .await
        .map_err(|e| DomainError::Provider(format!("OAuth callback read error: {e}")))?;
    let req_text = String::from_utf8_lossy(&buf[..n]);
    let (code, state) = parse_oauth_callback_request(&req_text)?;
    if state != pkce.state {
        let _ = stream
            .write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Type: text/plain\r\n\r\nOAuth state mismatch. Please retry.")
            .await;
        return Err(DomainError::Security("Google Calendar OAuth state mismatch".into()));
    }
    let _ = stream
        .write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\n\r\n<html><body style='font-family:system-ui;padding:40px'><h2>Google Calendar Connected!</h2><p>You can close this tab and return to AI Sales OS.</p></body></html>")
        .await;

    let tokens = exchange_auth_code(
        &cid,
        clean_secret.as_deref(),
        &code,
        &pkce.verifier,
        &redirect_uri,
    )
    .await?;
    let refresh_token = tokens.refresh_token.ok_or_else(|| {
        DomainError::Provider("Google did not return a refresh_token (ensure prompt=consent).".into())
    })?;

    // Best-effort fetch primary calendar email/id.
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| DomainError::Provider(e.to_string()))?;
    let calendar_email = match client
        .get("https://www.googleapis.com/calendar/v3/calendars/primary")
        .bearer_auth(&tokens.access_token)
        .send()
        .await
    {
        Ok(resp) if resp.status().is_success() => resp
            .json::<serde_json::Value>()
            .await
            .ok()
            .and_then(|v| v["id"].as_str().map(str::to_string)),
        _ => login_hint,
    };

    let stored = StoredGcalOAuth {
        client_id: cid,
        client_secret: clean_secret,
        refresh_token,
        calendar_email: calendar_email.clone(),
    };
    secrets.set_secret(KC_GCAL_OAUTH, &serde_json::to_string(&stored).unwrap_or_default())?;
    Ok(GoogleCalendarStatus {
        connected: true,
        calendar_email,
        note: "Google Calendar connected — confirmed meetings auto-create Google Meet links & send invites/reminders.".into(),
    })
}

/// Creates a real Google Calendar event + real Google Meet room + `sendUpdates=all` email invites & reminders.
/// If Google Calendar is NOT connected yet, marks the meeting honestly as `agreed_pending_gcal` instead of faking a link.
pub async fn confirm_meeting_with_google_meet(
    db: &Database,
    secrets: &Arc<dyn SecretStore>,
    meeting_id: &str,
) -> DomainResult<ConfirmedMeetResult> {
    let row = sqlx::query(
        "SELECT id, contact_id, title, scheduled_at, duration_minutes, notes, meeting_url, status
         FROM meetings WHERE id = ?",
    )
    .bind(meeting_id)
    .fetch_optional(db.pool())
    .await
    .map_err(|e| DomainError::Storage(e.to_string()))?
    .ok_or_else(|| DomainError::NotFound {
        entity: "meeting".into(),
        id: meeting_id.into(),
    })?;

    let title: String = row.get("title");
    let scheduled_at: String = row.get("scheduled_at");
    let duration_mins: i64 = row.get::<Option<i64>, _>("duration_minutes").unwrap_or(30).max(15);
    let notes: String = row.get::<Option<String>, _>("notes").unwrap_or_default();
    let contact_id: Option<String> = row.get("contact_id");

    let mut attendee_email = extract_email_from_notes(&notes);
    if attendee_email.is_none() {
        if let Some(cid) = contact_id.as_deref() {
            attendee_email = sqlx::query("SELECT email FROM contacts WHERE id = ?")
                .bind(cid)
                .fetch_optional(db.pool())
                .await
                .ok()
                .flatten()
                .and_then(|r| r.get::<Option<String>, _>("email"))
                .filter(|e| e.contains('@'));
        }
    }

    let Some(raw_oauth) = get_secret_nonblocking(secrets, KC_GCAL_OAUTH).await else {
        let _ = sqlx::query("UPDATE meetings SET status = 'agreed_pending_gcal' WHERE id = ?")
            .bind(meeting_id)
            .execute(db.pool())
            .await;
        let _ = db
            .log_audit(
                "meeting_agreed_pending_gcal",
                Some("meeting"),
                Some(meeting_id),
                Some(json!({ "attendee": attendee_email, "scheduled_at": scheduled_at })),
            )
            .await;
        return Ok(ConfirmedMeetResult {
            meeting_id: meeting_id.into(),
            status: "agreed_pending_gcal".into(),
            meet_url: row.get("meeting_url"),
            calendar_event_id: None,
            attendee_email,
            invites_sent: false,
            note: "Client agreed — marked agreed_pending_gcal. Connect Google Calendar OAuth in Meetings & Calendar to auto-create the Google Meet room and send calendar invites.".into(),
        });
    };

    let stored: StoredGcalOAuth = serde_json::from_str(&raw_oauth)
        .map_err(|_| DomainError::Security("Invalid Google Calendar credential in Keychain".into()))?;
    let start_dt = parse_rfc3339_utc(&scheduled_at).ok_or_else(|| {
        DomainError::Validation(format!("Invalid meeting timestamp '{scheduled_at}'"))
    })?;
    let end_dt = start_dt + chrono::Duration::minutes(duration_mins);

    let tokens = refresh_access_token(
        &stored.client_id,
        stored.client_secret.as_deref(),
        &stored.refresh_token,
    )
    .await?;

    let mut attendees = Vec::new();
    if let Some(ref em) = attendee_email {
        attendees.push(json!({ "email": em }));
    }

    let event_body = json!({
        "summary": title,
        "description": notes,
        "start": { "dateTime": start_dt.to_rfc3339(), "timeZone": "UTC" },
        "end": { "dateTime": end_dt.to_rfc3339(), "timeZone": "UTC" },
        "attendees": attendees,
        "conferenceData": {
            "createRequest": {
                "requestId": new_id(),
                "conferenceSolutionKey": { "type": "hangoutsMeet" }
            }
        },
        "reminders": {
            "useDefault": false,
            "overrides": [
                { "method": "email", "minutes": 60 },
                { "method": "popup", "minutes": 10 }
            ]
        }
    });

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| DomainError::Provider(e.to_string()))?;
    let resp = client
        .post("https://www.googleapis.com/calendar/v3/calendars/primary/events?conferenceDataVersion=1&sendUpdates=all")
        .bearer_auth(&tokens.access_token)
        .json(&event_body)
        .send()
        .await
        .map_err(|e| DomainError::Provider(format!("Google Calendar API error: {e}")))?;
    let status = resp.status();
    let body: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| DomainError::Provider(format!("Google Calendar JSON error: {e}")))?;
    if !status.is_success() {
        let msg = body["error"]["message"].as_str().unwrap_or("event creation failed");
        return Err(DomainError::Provider(format!(
            "Google Calendar HTTP {status}: {msg}"
        )));
    }

    let event_id = body["id"].as_str().map(str::to_string);
    let meet_url = body["hangoutLink"]
        .as_str()
        .map(str::to_string)
        .or_else(|| {
            body["conferenceData"]["entryPoints"]
                .as_array()
                .and_then(|arr| {
                    arr.iter()
                        .find(|ep| ep["entryPointType"] == "video")
                        .and_then(|ep| ep["uri"].as_str().map(str::to_string))
                })
        });

    sqlx::query(
        "UPDATE meetings SET status = 'confirmed', meeting_url = COALESCE(?, meeting_url) WHERE id = ?",
    )
    .bind(&meet_url)
    .bind(meeting_id)
    .execute(db.pool())
    .await
    .map_err(|e| DomainError::Storage(e.to_string()))?;

    let _ = db
        .log_audit(
            "meeting_auto_confirmed",
            Some("meeting"),
            Some(meeting_id),
            Some(json!({
                "event_id": event_id,
                "meet_url": meet_url,
                "attendee": attendee_email,
                "send_updates": "all",
            })),
        )
        .await;

    Ok(ConfirmedMeetResult {
        meeting_id: meeting_id.into(),
        status: "confirmed".into(),
        meet_url,
        calendar_event_id: event_id,
        attendee_email,
        invites_sent: true,
        note: "Confirmed! Google Calendar event & Google Meet room created, and email invites/reminders sent via Google.".into(),
    })
}

impl AppServices {
    pub async fn get_google_oauth_config(&self) -> DomainResult<GoogleOAuthConfigStatus> {
        Ok(get_google_oauth_config(&self.secrets).await)
    }

    pub async fn save_google_oauth_config(
        &self,
        client_id: String,
        client_secret: Option<String>,
    ) -> DomainResult<GoogleOAuthConfigStatus> {
        save_google_oauth_config(&self.secrets, client_id, client_secret).await
    }

    pub async fn get_google_calendar_status(&self) -> DomainResult<GoogleCalendarStatus> {
        Ok(get_google_calendar_status(&self.secrets).await)
    }

    pub async fn connect_google_calendar_browser(
        &self,
        client_id: Option<String>,
        client_secret: Option<String>,
        login_hint: Option<String>,
    ) -> DomainResult<GoogleCalendarStatus> {
        connect_google_calendar_browser(&self.secrets, client_id, client_secret, login_hint).await
    }

    pub async fn confirm_meeting_with_google_meet(
        &self,
        meeting_id: String,
    ) -> DomainResult<ConfirmedMeetResult> {
        confirm_meeting_with_google_meet(&self.db, &self.secrets, &meeting_id).await
    }

    pub async fn disconnect_google_calendar(&self) -> DomainResult<()> {
        disconnect_google_calendar(&self.secrets)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_oauth_scope_cleanly_for_calendar() {
        let orig = "https://accounts.google.com/o/oauth2/v2/auth?client_id=abc&scope=https%3A%2F%2Fmail.google.com%2F&state=xyz";
        let updated = replace_oauth_scope(orig, GCAL_SCOPE);
        assert!(updated.contains("scope=https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fcalendar.events"));
        assert!(!updated.contains("mail.google.com"));
        assert!(updated.contains("state=xyz"));
    }

    #[tokio::test]
    async fn pending_gcal_never_fakes_meet_link_or_confirmation() {
        let db = Database::open_in_memory().await.unwrap();
        let secrets: Arc<dyn SecretStore> = Arc::new(security::InMemorySecretStore::new());
        sqlx::query(
            "INSERT INTO meetings (id, title, scheduled_at, duration_minutes, status, notes, created_at)
             VALUES ('m-test', 'Call: Ada', '2027-01-10T15:00:00Z', 30, 'tentative', 'Email: ada@acme.io', '2026-12-30T00:00:00Z')",
        )
        .execute(db.pool())
        .await
        .unwrap();

        let res = confirm_meeting_with_google_meet(&db, &secrets, "m-test").await.unwrap();
        assert_eq!(res.status, "agreed_pending_gcal");
        assert!(!res.invites_sent);
        assert!(res.meet_url.is_none());
    }
}

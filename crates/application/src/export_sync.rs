use crate::{get_secret_nonblocking, AppServices};
use database::CuratedLead;
use domain::{DomainError, DomainResult};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;

const KC_MAILCHIMP_API_KEY: &str = "esp/mailchimp-api-key";
const KC_SENDPULSE_CLIENT_ID: &str = "esp/sendpulse-client-id";
const KC_SENDPULSE_CLIENT_SECRET: &str = "esp/sendpulse-client-secret";
const KC_WEBHOOK_TOKEN: &str = "esp/webhook-token";
const SETTINGS_KEY: &str = "esp_sync_config";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContactExportResult {
    pub path: String,
    pub filename: String,
    pub row_count: usize,
    pub csv: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EspSyncConfig {
    pub mailchimp_configured: bool,
    pub mailchimp_list_id: Option<String>,
    pub sendpulse_configured: bool,
    pub sendpulse_book_id: Option<String>,
    pub webhook_configured: bool,
    pub webhook_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EspSyncResult {
    pub provider: String,
    pub attempted: usize,
    pub synced: usize,
    pub failed: usize,
    pub skipped: usize,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct EspSettingsStored {
    mailchimp_list_id: Option<String>,
    sendpulse_book_id: Option<String>,
    webhook_url: Option<String>,
}

pub fn split_full_name(full_name: Option<&str>) -> (&str, &str) {
    let trimmed = full_name.unwrap_or("").trim();
    if trimmed.is_empty() {
        return ("", "");
    }
    match trimmed.split_once(char::is_whitespace) {
        Some((first, rest)) => (first.trim(), rest.trim()),
        None => (trimmed, ""),
    }
}

fn csv_escape(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn csv_row(fields: &[&str]) -> String {
    fields
        .iter()
        .map(|f| csv_escape(f))
        .collect::<Vec<_>>()
        .join(",")
}

pub fn matches_export_segment(lead: &CuratedLead, segment: &str, include_suppressed: bool) -> bool {
    if !include_suppressed && lead.is_suppressed {
        return false;
    }
    let has_email = lead
        .email
        .as_deref()
        .map(|e| !e.trim().is_empty())
        .unwrap_or(false);
    match segment.trim().to_ascii_lowercase().as_str() {
        "green" | "ready" => lead.signal == "green",
        "yellow" | "review" => lead.signal == "yellow",
        "linkedin" => lead.signal == "linkedin",
        "red" | "blocked" => lead.signal == "red",
        "with_email" | "email" => has_email,
        _ => true,
    }
}

pub fn build_contacts_csv(
    leads: &[CuratedLead],
    segment: &str,
    format: &str,
    include_suppressed: bool,
) -> (String, usize) {
    let fmt = format.trim().to_ascii_lowercase();
    let mut lines = Vec::new();
    let mut count = 0usize;

    match fmt.as_str() {
        "mailchimp" => {
            lines.push(
                "Email Address,First Name,Last Name,Company,Phone,Job Title,Country,Tags"
                    .to_string(),
            );
            for l in leads {
                if !matches_export_segment(l, segment, include_suppressed) {
                    continue;
                }
                let Some(email) = l.email.as_deref().map(str::trim).filter(|s| !s.is_empty()) else {
                    continue;
                };
                let (first, last) = split_full_name(l.full_name.as_deref());
                let tags = format!("ai-sales-os,{}", l.signal);
                lines.push(csv_row(&[
                    email,
                    first,
                    last,
                    &l.company_name,
                    l.phone.as_deref().unwrap_or(""),
                    l.job_title.as_deref().unwrap_or(""),
                    l.country.as_deref().unwrap_or(""),
                    &tags,
                ]));
                count += 1;
            }
        }
        "sendpulse" => {
            lines.push("Email,Name,Company,Phone,Job Title,Country,LinkedIn,Signal".to_string());
            for l in leads {
                if !matches_export_segment(l, segment, include_suppressed) {
                    continue;
                }
                let Some(email) = l.email.as_deref().map(str::trim).filter(|s| !s.is_empty()) else {
                    continue;
                };
                lines.push(csv_row(&[
                    email,
                    l.full_name.as_deref().unwrap_or(""),
                    &l.company_name,
                    l.phone.as_deref().unwrap_or(""),
                    l.job_title.as_deref().unwrap_or(""),
                    l.country.as_deref().unwrap_or(""),
                    l.linkedin_url.as_deref().unwrap_or(""),
                    &l.signal,
                ]));
                count += 1;
            }
        }
        _ => {
            lines.push(
                "Signal,Readiness,Full Name,Job Title,Seniority,Email,Email Status,Bounce Risk,Phone,LinkedIn URL,Company,Domain,Score,Industry,City,Country,Company Size,Legal Jurisdiction,Legal Basis,Source,Pain Point,Pitch Summary"
                    .to_string(),
            );
            for l in leads {
                if !matches_export_segment(l, segment, include_suppressed) {
                    continue;
                }
                let score_s = format!("{:.0}", l.company_score);
                lines.push(csv_row(&[
                    &l.signal,
                    &l.readiness_label,
                    l.full_name.as_deref().unwrap_or(""),
                    l.job_title.as_deref().unwrap_or(""),
                    l.seniority.as_deref().unwrap_or(""),
                    l.email.as_deref().unwrap_or(""),
                    &l.email_status,
                    l.bounce_risk.as_deref().unwrap_or(""),
                    l.phone.as_deref().unwrap_or(""),
                    l.linkedin_url.as_deref().unwrap_or(""),
                    &l.company_name,
                    l.company_domain.as_deref().unwrap_or(""),
                    &score_s,
                    l.industry.as_deref().unwrap_or(""),
                    l.city.as_deref().unwrap_or(""),
                    l.country.as_deref().unwrap_or(""),
                    l.employee_range.as_deref().unwrap_or(""),
                    l.jurisdiction.as_deref().unwrap_or(""),
                    l.legal_basis.as_deref().unwrap_or(""),
                    l.collection_source.as_deref().unwrap_or(""),
                    l.pain_point.as_deref().unwrap_or(""),
                    l.pitch_summary.as_deref().unwrap_or(""),
                ]));
                count += 1;
            }
        }
    }

    (lines.join("\n") + "\n", count)
}

fn mailchimp_datacenter(api_key: &str) -> DomainResult<&str> {
    api_key
        .rsplit_once('-')
        .map(|(_, dc)| dc.trim())
        .filter(|dc| !dc.is_empty() && dc.chars().all(|c| c.is_ascii_alphanumeric()))
        .ok_or_else(|| {
            DomainError::Validation(
                "Mailchimp API key must end with a datacenter suffix like '-us21'".into(),
            )
        })
}

fn eligible_for_esp_sync(lead: &CuratedLead, segment: &str) -> bool {
    if lead.is_suppressed {
        return false;
    }
    if matches!(lead.email_status.as_str(), "invalid" | "disposable") {
        return false;
    }
    if lead.bounce_risk.as_deref() == Some("certain_bounce") {
        return false;
    }
    if !matches_export_segment(lead, segment, false) {
        return false;
    }
    lead.email
        .as_deref()
        .map(|e| e.trim().contains('@'))
        .unwrap_or(false)
}

impl AppServices {
    pub async fn export_contacts_csv(
        &self,
        segment: &str,
        format: &str,
        include_suppressed: bool,
    ) -> DomainResult<ContactExportResult> {
        let leads = self.contact_repo.list_curated_leads(10_000).await?;
        let (csv, row_count) = build_contacts_csv(&leads, segment, format, include_suppressed);
        std::fs::create_dir_all(&self.paths.exports_dir)
            .map_err(|e| DomainError::Storage(format!("failed creating exports dir: {e}")))?;
        let stamp = chrono::Utc::now().format("%Y%m%d-%H%M%S");
        let safe_seg: String = segment
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .collect();
        let safe_fmt: String = format
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .collect();
        let filename = format!("ai-sales-os-{safe_fmt}-{safe_seg}-{stamp}.csv");
        let path = self.paths.exports_dir.join(&filename);
        std::fs::write(&path, &csv)
            .map_err(|e| DomainError::Storage(format!("failed writing CSV export: {e}")))?;
        let _ = self
            .db
            .log_audit(
                "contacts_exported",
                Some("export"),
                None,
                Some(json!({
                    "filename": filename,
                    "segment": segment,
                    "format": format,
                    "row_count": row_count,
                    "include_suppressed": include_suppressed,
                })),
            )
            .await;
        Ok(ContactExportResult {
            path: path.to_string_lossy().to_string(),
            filename,
            row_count,
            csv,
        })
    }

    async fn load_esp_settings(&self) -> EspSettingsStored {
        self.agency_repo
            .get_setting(SETTINGS_KEY)
            .await
            .ok()
            .flatten()
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default()
    }

    pub async fn get_esp_sync_config(&self) -> DomainResult<EspSyncConfig> {
        let stored = self.load_esp_settings().await;
        let mailchimp_configured = get_secret_nonblocking(&self.secrets, KC_MAILCHIMP_API_KEY)
            .await
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false)
            && stored
                .mailchimp_list_id
                .as_deref()
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false);
        let sendpulse_configured = get_secret_nonblocking(&self.secrets, KC_SENDPULSE_CLIENT_ID)
            .await
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false)
            && get_secret_nonblocking(&self.secrets, KC_SENDPULSE_CLIENT_SECRET)
                .await
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false)
            && stored
                .sendpulse_book_id
                .as_deref()
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false);
        let webhook_configured = stored
            .webhook_url
            .as_deref()
            .map(|s| s.starts_with("http://") || s.starts_with("https://"))
            .unwrap_or(false);

        Ok(EspSyncConfig {
            mailchimp_configured,
            mailchimp_list_id: stored.mailchimp_list_id,
            sendpulse_configured,
            sendpulse_book_id: stored.sendpulse_book_id,
            webhook_configured,
            webhook_url: stored.webhook_url,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn save_esp_sync_config(
        &self,
        mailchimp_api_key: Option<String>,
        mailchimp_list_id: Option<String>,
        sendpulse_client_id: Option<String>,
        sendpulse_client_secret: Option<String>,
        sendpulse_book_id: Option<String>,
        webhook_url: Option<String>,
        webhook_token: Option<String>,
    ) -> DomainResult<EspSyncConfig> {
        let mut stored = self.load_esp_settings().await;
        if let Some(k) = mailchimp_api_key.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
            let _ = mailchimp_datacenter(&k)?;
            self.secrets.set_secret(KC_MAILCHIMP_API_KEY, &k)?;
        }
        if let Some(id) = mailchimp_list_id {
            let t = id.trim().to_string();
            stored.mailchimp_list_id = if t.is_empty() { None } else { Some(t) };
        }
        if let Some(id) = sendpulse_client_id.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
            self.secrets.set_secret(KC_SENDPULSE_CLIENT_ID, &id)?;
        }
        if let Some(sec) = sendpulse_client_secret.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
            self.secrets.set_secret(KC_SENDPULSE_CLIENT_SECRET, &sec)?;
        }
        if let Some(book) = sendpulse_book_id {
            let t = book.trim().to_string();
            stored.sendpulse_book_id = if t.is_empty() { None } else { Some(t) };
        }
        if let Some(url) = webhook_url {
            let t = url.trim().to_string();
            if !t.is_empty() && !(t.starts_with("http://") || t.starts_with("https://")) {
                return Err(DomainError::Validation(
                    "Webhook URL must start with http:// or https://".into(),
                ));
            }
            stored.webhook_url = if t.is_empty() { None } else { Some(t) };
        }
        if let Some(tok) = webhook_token.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
            self.secrets.set_secret(KC_WEBHOOK_TOKEN, &tok)?;
        }
        self.agency_repo
            .set_setting(SETTINGS_KEY, serde_json::to_value(&stored).unwrap_or_default())
            .await?;
        self.get_esp_sync_config().await
    }

    pub async fn sync_contacts_to_mailchimp(
        &self,
        segment: &str,
        tag: Option<String>,
    ) -> DomainResult<EspSyncResult> {
        let api_key = get_secret_nonblocking(&self.secrets, KC_MAILCHIMP_API_KEY)
            .await
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| DomainError::Validation("Mailchimp API key not configured".into()))?;
        let dc = mailchimp_datacenter(&api_key)?;
        let stored = self.load_esp_settings().await;
        let list_id = stored
            .mailchimp_list_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| DomainError::Validation("Mailchimp Audience/List ID not configured".into()))?;

        let all_leads = self.contact_repo.list_curated_leads(10_000).await?;
        let eligible: Vec<&CuratedLead> = all_leads
            .iter()
            .filter(|l| eligible_for_esp_sync(l, segment))
            .collect();
        let skipped = all_leads.len().saturating_sub(eligible.len());
        let tag_val = tag
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("ai-sales-os");

        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|e| DomainError::Provider(e.to_string()))?;
        let url = format!("https://{dc}.api.mailchimp.com/3.0/lists/{list_id}");

        let mut synced = 0usize;
        let mut failed = 0usize;
        let mut errors = Vec::new();

        for chunk in eligible.chunks(400) {
            let members: Vec<Value> = chunk
                .iter()
                .map(|l| {
                    let (first, last) = split_full_name(l.full_name.as_deref());
                    json!({
                        "email_address": l.email.as_deref().unwrap_or("").trim(),
                        "status": "subscribed",
                        "merge_fields": {
                            "FNAME": first,
                            "LNAME": last,
                            "COMPANY": l.company_name,
                            "PHONE": l.phone.as_deref().unwrap_or(""),
                        },
                        "tags": [tag_val, format!("signal-{}", l.signal)],
                    })
                })
                .collect();

            let resp = client
                .post(&url)
                .basic_auth("anystring", Some(&api_key))
                .json(&json!({ "members": members, "update_existing": true }))
                .send()
                .await
                .map_err(|e| DomainError::Provider(format!("Mailchimp request failed: {e}")))?;
            let status = resp.status();
            let body: Value = resp
                .json()
                .await
                .unwrap_or_else(|_| json!({ "detail": "non-JSON response" }));
            if !status.is_success() {
                failed += chunk.len();
                errors.push(format!(
                    "HTTP {status}: {}",
                    body["detail"].as_str().unwrap_or("Mailchimp API error")
                ));
                continue;
            }
            let created = body["total_created"].as_u64().unwrap_or(0) as usize;
            let updated = body["total_updated"].as_u64().unwrap_or(0) as usize;
            let err_cnt = body["error_count"].as_u64().unwrap_or(0) as usize;
            synced += created + updated;
            failed += err_cnt;
            if let Some(arr) = body["errors"].as_array() {
                for e in arr.iter().take(5) {
                    let em = e["email_address"].as_str().unwrap_or("");
                    let msg = e["error"].as_str().unwrap_or("rejected");
                    errors.push(format!("{em}: {msg}"));
                }
            }
        }

        let _ = self
            .db
            .log_audit(
                "esp_sync_mailchimp",
                Some("sync"),
                None,
                Some(json!({ "segment": segment, "synced": synced, "failed": failed })),
            )
            .await;

        Ok(EspSyncResult {
            provider: "mailchimp".into(),
            attempted: eligible.len(),
            synced,
            failed,
            skipped,
            errors,
        })
    }

    pub async fn sync_contacts_to_sendpulse(&self, segment: &str) -> DomainResult<EspSyncResult> {
        let client_id = get_secret_nonblocking(&self.secrets, KC_SENDPULSE_CLIENT_ID)
            .await
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| DomainError::Validation("SendPulse Client ID not configured".into()))?;
        let client_secret = get_secret_nonblocking(&self.secrets, KC_SENDPULSE_CLIENT_SECRET)
            .await
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| DomainError::Validation("SendPulse Client Secret not configured".into()))?;
        let stored = self.load_esp_settings().await;
        let book_id = stored
            .sendpulse_book_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| DomainError::Validation("SendPulse Address Book ID not configured".into()))?;

        let all_leads = self.contact_repo.list_curated_leads(10_000).await?;
        let eligible: Vec<&CuratedLead> = all_leads
            .iter()
            .filter(|l| eligible_for_esp_sync(l, segment))
            .collect();
        let skipped = all_leads.len().saturating_sub(eligible.len());

        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|e| DomainError::Provider(e.to_string()))?;

        let tok_resp = client
            .post("https://api.sendpulse.com/oauth/access_token")
            .json(&json!({
                "grant_type": "client_credentials",
                "client_id": client_id,
                "client_secret": client_secret,
            }))
            .send()
            .await
            .map_err(|e| DomainError::Provider(format!("SendPulse auth failed: {e}")))?;
        let tok_status = tok_resp.status();
        let tok_body: Value = tok_resp.json().await.unwrap_or_default();
        let access_token = tok_body["access_token"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                DomainError::Provider(format!(
                    "SendPulse OAuth token failed (HTTP {tok_status}): {}",
                    tok_body["message"].as_str().unwrap_or("invalid credentials")
                ))
            })?;

        let url = format!("https://api.sendpulse.com/addressbooks/{book_id}/emails");
        let mut synced = 0usize;
        let mut failed = 0usize;
        let mut errors = Vec::new();

        for chunk in eligible.chunks(500) {
            let emails: Vec<Value> = chunk
                .iter()
                .map(|l| {
                    json!({
                        "email": l.email.as_deref().unwrap_or("").trim(),
                        "variables": {
                            "Name": l.full_name.as_deref().unwrap_or(""),
                            "Company": l.company_name,
                            "Phone": l.phone.as_deref().unwrap_or(""),
                            "JobTitle": l.job_title.as_deref().unwrap_or(""),
                            "Country": l.country.as_deref().unwrap_or(""),
                            "LinkedIn": l.linkedin_url.as_deref().unwrap_or(""),
                            "Signal": l.signal,
                        }
                    })
                })
                .collect();

            let resp = client
                .post(&url)
                .bearer_auth(access_token)
                .json(&json!({ "emails": emails }))
                .send()
                .await
                .map_err(|e| DomainError::Provider(format!("SendPulse sync failed: {e}")))?;
            let status = resp.status();
            if status.is_success() {
                synced += chunk.len();
            } else {
                failed += chunk.len();
                let txt = resp.text().await.unwrap_or_default();
                errors.push(format!("HTTP {status}: {}", &txt[..txt.len().min(200)]));
            }
        }

        let _ = self
            .db
            .log_audit(
                "esp_sync_sendpulse",
                Some("sync"),
                None,
                Some(json!({ "segment": segment, "synced": synced, "failed": failed })),
            )
            .await;

        Ok(EspSyncResult {
            provider: "sendpulse".into(),
            attempted: eligible.len(),
            synced,
            failed,
            skipped,
            errors,
        })
    }

    pub async fn sync_contacts_to_webhook(&self, segment: &str) -> DomainResult<EspSyncResult> {
        let stored = self.load_esp_settings().await;
        let url = stored
            .webhook_url
            .as_deref()
            .map(str::trim)
            .filter(|s| s.starts_with("http://") || s.starts_with("https://"))
            .ok_or_else(|| DomainError::Validation("Webhook URL not configured".into()))?;
        let token = get_secret_nonblocking(&self.secrets, KC_WEBHOOK_TOKEN).await;

        let all_leads = self.contact_repo.list_curated_leads(10_000).await?;
        let eligible: Vec<&CuratedLead> = all_leads
            .iter()
            .filter(|l| matches_export_segment(l, segment, false))
            .collect();
        let skipped = all_leads.len().saturating_sub(eligible.len());

        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|e| DomainError::Provider(e.to_string()))?;

        let mut req = client.post(url).json(&json!({
            "source": "ai-sales-os",
            "segment": segment,
            "exported_at": domain::now_iso(),
            "count": eligible.len(),
            "contacts": eligible,
        }));
        if let Some(tok) = token.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            req = req.bearer_auth(tok);
        }

        let resp = req
            .send()
            .await
            .map_err(|e| DomainError::Provider(format!("Webhook request failed: {e}")))?;
        let status = resp.status();
        let (synced, failed, errors) = if status.is_success() {
            (eligible.len(), 0, Vec::new())
        } else {
            let txt = resp.text().await.unwrap_or_default();
            (
                0,
                eligible.len(),
                vec![format!("HTTP {status}: {}", &txt[..txt.len().min(200)])],
            )
        };

        let _ = self
            .db
            .log_audit(
                "esp_sync_webhook",
                Some("sync"),
                None,
                Some(json!({ "segment": segment, "synced": synced, "failed": failed })),
            )
            .await;

        Ok(EspSyncResult {
            provider: "webhook".into(),
            attempted: eligible.len(),
            synced,
            failed,
            skipped,
            errors,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_lead(signal: &str, email: Option<&str>, suppressed: bool) -> CuratedLead {
        CuratedLead {
            contact_id: "c1".into(),
            company_id: "co1".into(),
            company_name: "Acme, Inc.".into(),
            company_domain: Some("acme.example".into()),
            company_score: 88.0,
            company_status: "researched".into(),
            industry: Some("SaaS".into()),
            city: Some("Austin".into()),
            country: Some("US".into()),
            employee_range: Some("20-50".into()),
            collection_source: Some("serper_search".into()),
            pain_point: Some("Manual \"ops\"".into()),
            pitch_summary: Some("Automate onboarding".into()),
            full_name: Some("Jane Doe".into()),
            job_title: Some("CEO".into()),
            seniority: Some("c_level".into()),
            email: email.map(str::to_string),
            phone: Some("+1-555-0100".into()),
            linkedin_url: Some("https://linkedin.com/in/janedoe".into()),
            email_status: "verified".into(),
            bounce_risk: Some("low".into()),
            is_role_based: false,
            catch_all: false,
            eligibility_result: Some("eligible".into()),
            jurisdiction: Some("us_can_spam".into()),
            legal_basis: Some("can_spam_b2b_opt_out".into()),
            eligibility_reason: None,
            is_suppressed: suppressed,
            signal: signal.into(),
            readiness_label: "Ready".into(),
        }
    }

    #[test]
    fn builds_standard_mailchimp_and_sendpulse_csv_excluding_suppressed() {
        let leads = vec![
            sample_lead("green", Some("jane@acme.example"), false),
            sample_lead("green", Some("unsub@acme.example"), true),
            sample_lead("linkedin", None, false),
        ];

        let (std_csv, std_n) = build_contacts_csv(&leads, "all", "standard", false);
        assert_eq!(std_n, 2);
        assert!(std_csv.contains("\"Acme, Inc.\""));
        assert!(std_csv.contains("\"Manual \"\"ops\"\"\""));
        assert!(!std_csv.contains("unsub@acme.example"));

        let (mc_csv, mc_n) = build_contacts_csv(&leads, "all", "mailchimp", false);
        assert_eq!(mc_n, 1);
        assert!(mc_csv.starts_with("Email Address,First Name,Last Name,Company,Phone,Job Title,Country,Tags\n"));
        assert!(mc_csv.contains("jane@acme.example,Jane,Doe,\"Acme, Inc.\""));

        let (sp_csv, sp_n) = build_contacts_csv(&leads, "green", "sendpulse", false);
        assert_eq!(sp_n, 1);
        assert!(sp_csv.starts_with("Email,Name,Company,Phone,Job Title,Country,LinkedIn,Signal\n"));
        assert!(sp_csv.contains("jane@acme.example,Jane Doe"));
    }

    #[test]
    fn parses_mailchimp_datacenter_suffix() {
        assert_eq!(mailchimp_datacenter("abc123-us21").unwrap(), "us21");
        assert!(mailchimp_datacenter("badkey").is_err());
    }
}

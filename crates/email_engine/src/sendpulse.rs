use async_trait::async_trait;
use domain::{
    DomainError, DomainResult, EmailProvider, OutboundEmailPayload, SecretStore, SendOutcome,
    SendResult,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;

pub const DEFAULT_SENDPULSE_BASE_URL: &str = "https://api.sendpulse.com";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SendPulseUserInfo {
    pub id: Option<i64>,
    pub name: Option<String>,
    pub email: Option<String>,
}

/// Simple, production-ready SendPulse REST API email provider using `Authorization: Bearer <API_KEY>` (no OAuth).
pub struct SendPulseEmailProvider {
    api_key: String,
    from_name: Option<String>,
    base_url: String,
    client: reqwest::Client,
}

impl SendPulseEmailProvider {
    pub fn new(api_key: String, from_name: Option<String>, base_url: Option<String>) -> DomainResult<Self> {
        let key = api_key.trim().to_string();
        if key.is_empty() {
            return Err(DomainError::Validation(
                "SENDPULSE_API_KEY is required".into(),
            ));
        }
        let base = base_url
            .unwrap_or_else(|| DEFAULT_SENDPULSE_BASE_URL.to_string())
            .trim_end_matches('/')
            .to_string();
        if !(base.starts_with("https://") || base.starts_with("http://")) {
            return Err(DomainError::Validation(
                "SENDPULSE_API_BASE_URL must start with http:// or https://".into(),
            ));
        }
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .build()
            .map_err(|e| DomainError::Provider(format!("sendpulse http client error: {e}")))?;
        Ok(Self {
            api_key: key,
            from_name: from_name.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
            base_url: base,
            client,
        })
    }

    pub fn from_secret_store(
        keychain_reference: &str,
        from_name: Option<String>,
        store: &dyn SecretStore,
    ) -> DomainResult<Self> {
        let api_key = store
            .get_secret(keychain_reference)?
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| {
                DomainError::Security(format!(
                    "missing SendPulse API key in Keychain for '{keychain_reference}'"
                ))
            })?;
        Self::new(api_key, from_name, None)
    }

    /// Calls `GET /user/info` using `Authorization: Bearer <SENDPULSE_API_KEY>`.
    pub async fn verify_auth(&self) -> DomainResult<SendPulseUserInfo> {
        let url = format!("{}/user/info", self.base_url);
        let resp = self
            .client
            .get(&url)
            .bearer_auth(&self.api_key)
            .send()
            .await
            .map_err(|e| DomainError::Provider(format!("sendpulse verifyAuth failed: {e}")))?;
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(format_sendpulse_error("verifyAuth", status.as_u16(), &text));
        }
        let parsed: SendPulseUserInfo = serde_json::from_str(&text)
            .map_err(|e| DomainError::Provider(format!("sendpulse invalid JSON: {e}")))?;
        Ok(parsed)
    }

    /// Builds the exact SendPulse `POST /smtp/emails` payload.
    pub fn build_payload(&self, msg: &OutboundEmailPayload) -> Value {
        let from_obj = match self.from_name.as_deref() {
            Some(name) => json!({ "email": msg.from_email, "name": name }),
            None => json!({ "email": msg.from_email }),
        };
        let html_body = msg
            .html_body
            .clone()
            .unwrap_or_else(|| format!("<p>{}</p>", msg.text_body.replace('\n', "<br/>")));
        let mut email_obj = json!({
            "subject": msg.subject,
            "html": html_body,
            "text": msg.text_body,
            "from": from_obj,
            "to": [{ "email": msg.to_email }],
        });
        if let Some(ref rt) = msg.reply_to {
            if !rt.trim().is_empty() {
                email_obj["reply_to"] = json!({ "email": rt.trim() });
            }
        }
        json!({ "email": email_obj })
    }

    /// Sends one email via `POST /smtp/emails`.
    pub async fn send_email(&self, msg: OutboundEmailPayload) -> DomainResult<SendResult> {
        let url = format!("{}/smtp/emails", self.base_url);
        let payload = self.build_payload(&msg);
        let resp = self
            .client
            .post(&url)
            .bearer_auth(&self.api_key)
            .json(&payload)
            .send()
            .await;

        let resp = match resp {
            Ok(r) => r,
            Err(e) if e.is_timeout() => {
                return Ok(SendResult {
                    status: SendOutcome::AmbiguousTimeout,
                    provider_message_id: None,
                    provider_response: Some(format!("timeout sending via sendpulse: {e}")),
                });
            }
            Err(e) => {
                return Err(DomainError::Provider(format!(
                    "sendpulse sendEmail failed: {e}"
                )));
            }
        };

        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(format_sendpulse_error("sendEmail", status.as_u16(), &text));
        }
        let body: Value = serde_json::from_str(&text).unwrap_or_default();
        let id = body["id"]
            .as_str()
            .map(str::to_string)
            .or_else(|| body["data"]["id"].as_str().map(str::to_string));
        Ok(SendResult {
            status: SendOutcome::Accepted,
            provider_message_id: id,
            provider_response: Some(text),
        })
    }
}

fn format_sendpulse_error(op: &str, status: u16, body: &str) -> DomainError {
    let snippet: String = body.chars().take(240).collect();
    let hint = match status {
        401 | 403 => " (check SENDPULSE_API_KEY)",
        422 => " (verify sender email/domain is Active in SendPulse)",
        429 => " (rate limit or sending quota reached — retry later)",
        _ => "",
    };
    DomainError::Provider(format!(
        "sendpulse {op} HTTP {status}{hint}: {snippet}"
    ))
}

#[async_trait]
impl EmailProvider for SendPulseEmailProvider {
    fn name(&self) -> &str {
        "sendpulse_api"
    }

    async fn send(&self, message: OutboundEmailPayload) -> DomainResult<SendResult> {
        self.send_email(message).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_exact_sendpulse_payload_and_formats_errors() {
        let p = SendPulseEmailProvider::new(
            "test-token".into(),
            Some("Cogwright".into()),
            None,
        )
        .unwrap();
        let payload = p.build_payload(&OutboundEmailPayload {
            from_email: "hello@cogwright.online".into(),
            to_email: "lead@example.com".into(),
            reply_to: Some("hello@cogwright.online".into()),
            subject: "Test".into(),
            text_body: "Hello".into(),
            html_body: Some("<p>Hello</p>".into()),
            message_id_header: None,
        });
        assert_eq!(payload["email"]["subject"], "Test");
        assert_eq!(payload["email"]["html"], "<p>Hello</p>");
        assert_eq!(payload["email"]["text"], "Hello");
        assert_eq!(payload["email"]["from"]["email"], "hello@cogwright.online");
        assert_eq!(payload["email"]["from"]["name"], "Cogwright");
        assert_eq!(payload["email"]["to"][0]["email"], "lead@example.com");

        let e422 = format_sendpulse_error("sendEmail", 422, r#"{"message":"Sender is not valid"}"#);
        assert!(e422.to_string().contains("422"));
        assert!(e422.to_string().contains("Active"));
        let e429 = format_sendpulse_error("sendEmail", 429, r#"{"message":"Too many requests"}"#);
        assert!(e429.to_string().contains("quota"));
    }
}

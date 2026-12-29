use async_trait::async_trait;
use domain::{DomainError, DomainResult, EmailProvider, OutboundEmailPayload, SecretStore, SendOutcome, SendResult};
use lettre::message::{header::ContentType, Mailbox, MultiPart, SinglePart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Tls, TlsParameters};
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use std::time::Duration;

#[derive(Clone)]
struct ListUnsubscribeHeader(String);

impl lettre::message::header::Header for ListUnsubscribeHeader {
    fn name() -> lettre::message::header::HeaderName {
        lettre::message::header::HeaderName::new_from_ascii_str("List-Unsubscribe")
    }

    fn parse(s: &str) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        Ok(Self(s.to_string()))
    }

    fn display(&self) -> lettre::message::header::HeaderValue {
        lettre::message::header::HeaderValue::new(Self::name(), self.0.clone())
    }
}

#[derive(Debug, Clone)]
pub struct SmtpConfig {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub keychain_reference: String,
    pub use_implicit_tls: bool,
}

impl SmtpConfig {
    pub fn from_account(
        host: String,
        port: u16,
        username: String,
        keychain_reference: String,
    ) -> Self {
        Self {
            host,
            port,
            username,
            keychain_reference,
            use_implicit_tls: port == 465,
        }
    }
}

pub fn build_mime_message(payload: &OutboundEmailPayload) -> DomainResult<Message> {
    let from: Mailbox = payload
        .from_email
        .parse()
        .map_err(|e| DomainError::Validation(format!("invalid from email: {e}")))?;
    let to: Mailbox = payload
        .to_email
        .parse()
        .map_err(|e| DomainError::Validation(format!("invalid to email: {e}")))?;

    let mut builder = Message::builder()
        .from(from)
        .to(to)
        .subject(&payload.subject);

    if let Some(ref reply_to) = payload.reply_to {
        let rt: Mailbox = reply_to
            .parse()
            .map_err(|e| DomainError::Validation(format!("invalid reply-to email: {e}")))?;
        builder = builder.reply_to(rt);
    }
    if let Some(ref mid) = payload.message_id_header {
        builder = builder.message_id(Some(mid.clone()));
    }
    // Add RFC 2369 List-Unsubscribe header so Gmail / Apple Mail / Outlook show native Unsubscribe
    let unsub_header = format!(
        "<mailto:{}?subject=Unsubscribe>",
        payload.from_email.trim()
    );
    builder = builder.header(ListUnsubscribeHeader(unsub_header));

    let msg = if let Some(ref html) = payload.html_body {
        builder.multipart(
            MultiPart::alternative()
                .singlepart(
                    SinglePart::builder()
                        .header(ContentType::TEXT_PLAIN)
                        .body(payload.text_body.clone()),
                )
                .singlepart(
                    SinglePart::builder()
                        .header(ContentType::TEXT_HTML)
                        .body(html.clone()),
                ),
        )
    } else {
        builder
            .header(ContentType::TEXT_PLAIN)
            .body(payload.text_body.clone())
    };

    msg.map_err(|e| DomainError::Validation(format!("failed building MIME email: {e}")))
}

/// Real Lettre-backed SMTP sender reading password strictly from `SecretStore` (macOS Keychain).
pub struct SmtpEmailProvider {
    config: SmtpConfig,
    password: String,
}

impl SmtpEmailProvider {
    pub fn from_secret_store(config: SmtpConfig, secrets: &dyn SecretStore) -> DomainResult<Self> {
        let password = secrets
            .get_secret(&config.keychain_reference)?
            .ok_or_else(|| {
                DomainError::Security(format!(
                    "missing Keychain secret for reference '{}'",
                    config.keychain_reference
                ))
            })?;
        Ok(Self { config, password })
    }

    fn build_transport(&self) -> DomainResult<AsyncSmtpTransport<Tokio1Executor>> {
        let creds = Credentials::new(self.config.username.clone(), self.password.clone());
        let tls_params = TlsParameters::new(self.config.host.clone())
            .map_err(|e| DomainError::Provider(format!("tls init failed: {e}")))?;
        let tls = if self.config.use_implicit_tls {
            Tls::Wrapper(tls_params)
        } else {
            Tls::Required(tls_params)
        };
        Ok(AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&self.config.host)
            .port(self.config.port)
            .tls(tls)
            .credentials(creds)
            .timeout(Some(Duration::from_secs(20)))
            .build())
    }

    pub async fn test_connection(&self) -> DomainResult<bool> {
        let transport = self.build_transport()?;
        transport
            .test_connection()
            .await
            .map_err(|e| DomainError::Provider(format!("smtp test failed: {e}")))
    }
}

#[async_trait]
impl EmailProvider for SmtpEmailProvider {
    fn name(&self) -> &str {
        "lettre_smtp"
    }

    async fn send(&self, payload: OutboundEmailPayload) -> DomainResult<SendResult> {
        let message = build_mime_message(&payload)?;
        let transport = self.build_transport()?;
        match transport.send(message).await {
            Ok(resp) => Ok(SendResult {
                provider_message_id: None,
                status: SendOutcome::Accepted,
                provider_response: Some(format!("{} {}", resp.code(), resp.message().collect::<Vec<_>>().join(" "))),
            }),
            Err(err) => {
                let text = err.to_string();
                let outcome = if err.is_timeout() || text.to_ascii_lowercase().contains("timed out") {
                    SendOutcome::AmbiguousTimeout
                } else if err.is_transient() {
                    SendOutcome::TemporaryFailure
                } else {
                    SendOutcome::PermanentFailure
                };
                Ok(SendResult {
                    provider_message_id: None,
                    status: outcome,
                    provider_response: Some(security::redact_secrets(&text)),
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_multipart_mime_message() {
        let payload = OutboundEmailPayload {
            from_email: "sales@example.com".into(),
            to_email: "cto@target.example".into(),
            reply_to: Some("founder@example.com".into()),
            subject: "Automation idea".into(),
            text_body: "Hello plain".into(),
            html_body: Some("<p>Hello html</p>".into()),
            message_id_header: None,
        };
        let msg = build_mime_message(&payload).unwrap();
        let raw = String::from_utf8(msg.formatted()).unwrap();
        assert!(raw.contains("Subject: Automation idea"));
        assert!(raw.contains("Hello plain"));
        assert!(raw.contains("<p>Hello html</p>"));
        assert!(raw.contains("Reply-To: founder@example.com"));
    }
}

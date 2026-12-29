use domain::{DomainError, DomainResult, SecretStore};
use rustls_pki_types::ServerName;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;

#[derive(Debug, Clone)]
pub struct ImapConfig {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub keychain_reference: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FetchedEmail {
    pub uid: String,
    pub message_id: String,
    pub from: String,
    pub to: String,
    pub subject: String,
    pub body_text: String,
    pub received_at: String,
}

/// Parses raw RFC 822 / IMF headers and body into a structured `FetchedEmail`.
pub fn parse_rfc822(uid: &str, raw: &str) -> FetchedEmail {
    let normalized = raw.replace("\r\n", "\n");
    let (header_block, body_block) = match normalized.split_once("\n\n") {
        Some((h, b)) => (h, b),
        None => (normalized.as_str(), ""),
    };

    let mut message_id = String::new();
    let mut from = String::new();
    let mut to = String::new();
    let mut subject = String::new();
    let mut current_key = String::new();
    let mut headers: Vec<(String, String)> = Vec::new();

    for line in header_block.lines() {
        if (line.starts_with(' ') || line.starts_with('\t')) && !current_key.is_empty() {
            if let Some((_, val)) = headers.last_mut() {
                val.push(' ');
                val.push_str(line.trim());
            }
        } else if let Some((k, v)) = line.split_once(':') {
            current_key = k.trim().to_ascii_lowercase();
            headers.push((current_key.clone(), v.trim().to_string()));
        }
    }

    for (k, v) in headers {
        match k.as_str() {
            "message-id" => message_id = v,
            "from" => from = extract_email_addr(&v),
            "to" => to = extract_email_addr(&v),
            "subject" => subject = v,
            _ => {}
        }
    }

    if message_id.is_empty() {
        message_id = format!("<imap-uid-{uid}@local>");
    }

    FetchedEmail {
        uid: uid.to_string(),
        message_id,
        from,
        to,
        subject,
        body_text: body_block.trim().to_string(),
        received_at: chrono::Utc::now().to_rfc3339(),
    }
}

fn extract_email_addr(header_val: &str) -> String {
    if let (Some(start), Some(end)) = (header_val.find('<'), header_val.find('>')) {
        if start < end {
            return header_val[start + 1..end].trim().to_ascii_lowercase();
        }
    }
    header_val.trim().to_ascii_lowercase()
}

fn imap_quote(s: &str) -> String {
    let escaped = s.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{escaped}\"")
}

/// Pure-Rust TLS IMAP client (`tokio-rustls` + `webpki-roots`, zero OpenSSL dependency).
/// Reads credentials strictly from `SecretStore` (macOS Keychain).
pub struct ImapSyncClient {
    config: ImapConfig,
    password: String,
}

impl ImapSyncClient {
    pub fn from_secret_store(config: ImapConfig, secrets: &dyn SecretStore) -> DomainResult<Self> {
        let password = secrets.get_secret(&config.keychain_reference)?.ok_or_else(|| {
            DomainError::Security(format!(
                "missing IMAP password in Keychain for '{}'",
                config.keychain_reference
            ))
        })?;
        Ok(Self { config, password })
    }

    async fn connect(&self) -> DomainResult<BufReader<tokio_rustls::client::TlsStream<TcpStream>>> {
        let addr = format!("{}:{}", self.config.host, self.config.port);
        let tcp = tokio::time::timeout(Duration::from_secs(15), TcpStream::connect(&addr))
            .await
            .map_err(|_| DomainError::Provider(format!("IMAP connect timeout: {addr}")))?
            .map_err(|e| DomainError::Provider(format!("IMAP connect failed: {e}")))?;

        let mut root_store = rustls::RootCertStore::empty();
        root_store.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        let tls_config = rustls::ClientConfig::builder_with_provider(Arc::new(
            rustls::crypto::aws_lc_rs::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .map_err(|e| DomainError::Provider(format!("IMAP TLS config error: {e}")))?
        .with_root_certificates(root_store)
        .with_no_client_auth();
        let connector = TlsConnector::from(Arc::new(tls_config));
        let server_name = ServerName::try_from(self.config.host.clone())
            .map_err(|e| DomainError::Validation(format!("invalid IMAP hostname: {e}")))?;
        let tls = connector
            .connect(server_name, tcp)
            .await
            .map_err(|e| DomainError::Provider(format!("IMAP TLS handshake failed: {e}")))?;

        let mut reader = BufReader::new(tls);
        let mut greeting = String::new();
        reader
            .read_line(&mut greeting)
            .await
            .map_err(|e| DomainError::Provider(format!("IMAP greeting failed: {e}")))?;
        Ok(reader)
    }

    async fn run_cmd(
        reader: &mut BufReader<tokio_rustls::client::TlsStream<TcpStream>>,
        tag: &str,
        command: &str,
    ) -> DomainResult<Vec<String>> {
        let line = format!("{tag} {command}\r\n");
        reader
            .get_mut()
            .write_all(line.as_bytes())
            .await
            .map_err(|e| DomainError::Provider(format!("IMAP write error: {e}")))?;
        let mut lines = Vec::new();
        loop {
            let mut buf = String::new();
            let n = tokio::time::timeout(Duration::from_secs(20), reader.read_line(&mut buf))
                .await
                .map_err(|_| DomainError::Provider("IMAP read timeout".into()))?
                .map_err(|e| DomainError::Provider(format!("IMAP read error: {e}")))?;
            if n == 0 {
                break;
            }
            if buf.starts_with(tag) {
                if !buf.contains(" OK") {
                    return Err(DomainError::Provider(format!(
                        "IMAP command rejected: {}",
                        security::redact_secrets(buf.trim())
                    )));
                }
                break;
            }
            lines.push(buf);
        }
        Ok(lines)
    }

    /// Tests TLS + LOGIN authentication against the configured IMAP mailbox.
    pub async fn test_connection(&self) -> DomainResult<bool> {
        let mut reader = self.connect().await?;
        let login = format!(
            "LOGIN {} {}",
            imap_quote(&self.config.username),
            imap_quote(&self.password)
        );
        Self::run_cmd(&mut reader, "A1", &login).await?;
        let _ = Self::run_cmd(&mut reader, "A2", "LOGOUT").await;
        Ok(true)
    }

    /// Fetches up to `limit` unseen messages from INBOX.
    pub async fn fetch_unseen(&self, limit: usize) -> DomainResult<Vec<FetchedEmail>> {
        let mut reader = self.connect().await?;
        let login = format!(
            "LOGIN {} {}",
            imap_quote(&self.config.username),
            imap_quote(&self.password)
        );
        Self::run_cmd(&mut reader, "A1", &login).await?;
        Self::run_cmd(&mut reader, "A2", "SELECT INBOX").await?;
        let search_lines = Self::run_cmd(&mut reader, "A3", "UID SEARCH UNSEEN").await?;

        let mut uids: Vec<String> = Vec::new();
        for l in search_lines {
            if let Some(rest) = l.strip_prefix("* SEARCH") {
                for tok in rest.split_whitespace() {
                    if tok.chars().all(|c| c.is_ascii_digit()) {
                        uids.push(tok.to_string());
                    }
                }
            }
        }
        uids.truncate(limit);

        let mut fetched = Vec::new();
        for (idx, uid) in uids.iter().enumerate() {
            let tag = format!("F{}", idx + 1);
            let cmd = format!("UID FETCH {uid} (BODY.PEEK[])");
            let write_line = format!("{tag} {cmd}\r\n");
            reader
                .get_mut()
                .write_all(write_line.as_bytes())
                .await
                .map_err(|e| DomainError::Provider(format!("IMAP fetch write error: {e}")))?;

            let mut header_line = String::new();
            reader
                .read_line(&mut header_line)
                .await
                .map_err(|e| DomainError::Provider(format!("IMAP fetch header error: {e}")))?;
            if let (Some(lbrace), Some(rbrace)) = (header_line.rfind('{'), header_line.rfind('}')) {
                if let Ok(len) = header_line[lbrace + 1..rbrace].trim().parse::<usize>() {
                    let capped = len.min(512 * 1024);
                    let mut raw = vec![0u8; capped];
                    reader
                        .read_exact(&mut raw)
                        .await
                        .map_err(|e| DomainError::Provider(format!("IMAP literal read error: {e}")))?;
                    let raw_text = String::from_utf8_lossy(&raw).into_owned();
                    fetched.push(parse_rfc822(uid, &raw_text));
                    // Drain until tag completion line.
                    let mut drain = String::new();
                    loop {
                        drain.clear();
                        let n = reader.read_line(&mut drain).await.unwrap_or(0);
                        if n == 0 || drain.starts_with(&tag) {
                            break;
                        }
                    }
                }
            }
        }

        let _ = Self::run_cmd(&mut reader, "Z9", "LOGOUT").await;
        Ok(fetched)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rfc822_reply_headers_and_body() {
        let raw = "From: Alex Rivera <Alex@Delta.Example>\r\n\
                   To: sales@agency.example\r\n\
                   Subject: Re: Automation\r\n\
                   \tquestion\r\n\
                   Message-ID: <reply-99@delta.example>\r\n\
                   \r\n\
                   Sounds good, let's schedule a call next Tuesday.";
        let parsed = parse_rfc822("42", raw);
        assert_eq!(parsed.uid, "42");
        assert_eq!(parsed.from, "alex@delta.example");
        assert_eq!(parsed.to, "sales@agency.example");
        assert_eq!(parsed.subject, "Re: Automation question");
        assert_eq!(parsed.message_id, "<reply-99@delta.example>");
        assert!(parsed.body_text.contains("schedule a call"));
    }
}

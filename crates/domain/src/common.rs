use chrono::{DateTime, Utc};
use sha2::{Digest, Sha256};
use uuid::Uuid;

pub fn new_id() -> String {
    Uuid::new_v4().to_string()
}

pub fn now_iso() -> String {
    Utc::now().to_rfc3339()
}

pub fn format_iso(dt: DateTime<Utc>) -> String {
    dt.to_rfc3339()
}

pub fn normalize_email(email: &str) -> String {
    email.trim().to_ascii_lowercase()
}

pub fn normalize_company_name(name: &str) -> String {
    let mut cleaned = name.trim().to_ascii_lowercase();
    for suffix in [
        " inc.", " inc", " llc.", " llc", " ltd.", " ltd", " corp.", " corp", " pty ltd",
        " limited", " co.", " gmbh",
    ] {
        if cleaned.ends_with(suffix) {
            let new_len = cleaned.len() - suffix.len();
            cleaned.truncate(new_len);
            cleaned = cleaned.trim().to_string();
        }
    }
    cleaned
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || c.is_whitespace())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Extract canonical domain from either a URL or bare hostname (strips scheme, `www.`, path, port).
pub fn normalize_domain(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    let candidate = if trimmed.contains("://") {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    };
    let parsed = url::Url::parse(&candidate).ok()?;
    let host = parsed.host_str()?.to_ascii_lowercase();
    let stripped = host.strip_prefix("www.").unwrap_or(&host).trim_end_matches('.');
    if stripped.is_empty() || !stripped.contains('.') {
        return None;
    }
    Some(stripped.to_string())
}

/// Deterministic SHA-256 hash used to lock approved email drafts.
/// Any edit to subject, plain-text body, or HTML body changes this hash and invalidates approval.
pub fn compute_draft_hash(subject: &str, text_body: &str, html_body: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(subject.trim().as_bytes());
    hasher.update(b"\x1f");
    hasher.update(text_body.trim().as_bytes());
    hasher.update(b"\x1f");
    hasher.update(html_body.trim().as_bytes());
    hex::encode(hasher.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_company_names_and_domains() {
        assert_eq!(normalize_company_name("Acme Corp."), "acme");
        assert_eq!(normalize_company_name("  Northstar  AI, LLC  "), "northstar ai");
        assert_eq!(
            normalize_domain("https://www.Example.COM/about?ref=1"),
            Some("example.com".to_string())
        );
        assert_eq!(normalize_domain("www.acme.io"), Some("acme.io".to_string()));
        assert_eq!(normalize_domain("notadomain"), None);
    }

    #[test]
    fn draft_hash_changes_on_any_content_edit() {
        let h1 = compute_draft_hash("Hello", "Body", "<p>Body</p>");
        let h2 = compute_draft_hash("Hello!", "Body", "<p>Body</p>");
        let h3 = compute_draft_hash("Hello", "Body", "<p>Body</p>");
        assert_eq!(h1, h3);
        assert_ne!(h1, h2);
    }
}

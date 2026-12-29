use database::{ContactRepo, Database};
use domain::{normalize_email, DomainResult, EmailVerificationRecord, EmailVerificationStatus};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use validator::ValidateEmail;

const DISPOSABLE_DOMAINS: &[&str] = &[
    "mailinator.com",
    "mailinator.net",
    "mailinator.org",
    "tempmail.com",
    "tempmail.io",
    "tempmail.net",
    "tempmail.de",
    "guerrillamail.com",
    "guerrillamail.org",
    "guerrillamail.net",
    "10minutemail.com",
    "throwawaymail.com",
    "yopmail.com",
    "yopmail.fr",
    "yopmail.net",
    "trashmail.com",
    "sharklasers.com",
    "getnada.com",
    "temp-mail.org",
    "fakeinbox.com",
    "dispostable.com",
    "maildrop.cc",
    "mintemail.com",
    "emailondeck.com",
    "moakt.com",
    "mohmal.com",
    "tempail.com",
    "burnermail.io",
];

const ROLE_PREFIXES: &[&str] = &[
    "info", "admin", "support", "help", "sales", "contact", "contacts", "hello", "hi", "office",
    "billing", "accounts", "finance", "hr", "careers", "jobs", "recruiting",
    "noreply", "no-reply", "donotreply", "webmaster", "postmaster", "abuse",
    "privacy", "legal", "security", "compliance", "press", "media", "pr",
    "marketing", "partners", "partnership", "team", "general", "enquiries",
    "enquiry", "inquiries", "inquiry", "bookings", "booking", "orders", "service",
];

pub fn suggest_typo_fix(domain: &str) -> Option<&'static str> {
    match domain {
        "gmal.com" | "gmial.com" | "gmaill.com" | "gmail.co" => Some("gmail.com"),
        "yaho.com" | "yahooo.com" | "yhoo.com" => Some("yahoo.com"),
        "hotmal.com" | "hotmial.com" | "hotnail.com" => Some("hotmail.com"),
        "outlok.com" | "outllok.com" => Some("outlook.com"),
        "iclod.com" | "icoud.com" => Some("icloud.com"),
        _ => None,
    }
}

pub fn is_role_based(local_part: &str) -> bool {
    ROLE_PREFIXES.contains(&local_part)
}

pub fn check_syntax_and_disposable(email: &str) -> EmailVerificationStatus {
    let normalized = normalize_email(email);
    if !normalized.validate_email() {
        return EmailVerificationStatus::Invalid;
    }
    let domain = normalized.split('@').nth(1).unwrap_or("");
    if DISPOSABLE_DOMAINS.contains(&domain)
        || domain.starts_with("tempmail.")
        || domain.starts_with("mailinator.")
        || domain.starts_with("yopmail.")
    {
        return EmailVerificationStatus::Disposable;
    }
    if suggest_typo_fix(domain).is_some() {
        return EmailVerificationStatus::Invalid;
    }
    EmailVerificationStatus::Unverified
}

#[derive(Debug, Clone)]
pub struct SmtpProbeOutcome {
    pub code: Option<u16>,
    pub catch_all: bool,
    pub reachable: bool,
}

async fn read_smtp_code(reader: &mut BufReader<TcpStream>) -> Option<u16> {
    let mut line = String::new();
    loop {
        line.clear();
        let Ok(Ok(n)) = tokio::time::timeout(Duration::from_secs(4), reader.read_line(&mut line)).await else {
            return None;
        };
        if n == 0 {
            return None;
        }
        let bytes = line.as_bytes();
        if bytes.len() >= 3
            && (bytes.len() == 3 || matches!(bytes[3], b' ' | b'\r' | b'\n'))
        {
            return line[..3].parse::<u16>().ok();
        }
    }
}

/// Performs a gentle, read-only SMTP `RCPT TO` bounce check on port 25 (no email is ever sent!).
/// Returns `reachable: false` cleanly when residential ISPs block outbound port 25.
pub async fn probe_smtp_mailbox(mx_host: &str, target_email: &str, domain: &str) -> SmtpProbeOutcome {
    let addr = format!("{}:25", mx_host.trim_end_matches('.'));
    let Ok(Ok(stream)) = tokio::time::timeout(Duration::from_secs(5), TcpStream::connect(&addr)).await else {
        return SmtpProbeOutcome { code: None, catch_all: false, reachable: false };
    };
    let mut reader = BufReader::new(stream);

    if read_smtp_code(&mut reader).await.is_none() {
        return SmtpProbeOutcome { code: None, catch_all: false, reachable: false };
    }
    let _ = reader.get_mut().write_all(b"EHLO verify.local\r\n").await;
    let _ = read_smtp_code(&mut reader).await;
    let _ = reader.get_mut().write_all(b"MAIL FROM:<verify@verify.local>\r\n").await;
    let _ = read_smtp_code(&mut reader).await;

    // Check target recipient
    let cmd = format!("RCPT TO:<{target_email}>\r\n");
    let _ = reader.get_mut().write_all(cmd.as_bytes()).await;
    let target_code = read_smtp_code(&mut reader).await;

    // If accepted, test a random bogus address on the same domain to detect catch-all servers
    let mut catch_all = false;
    if matches!(target_code, Some(250 | 251)) {
        let bogus = format!("RCPT TO:<nonexistent-check-994827@{domain}>\r\n");
        let _ = reader.get_mut().write_all(bogus.as_bytes()).await;
        if matches!(read_smtp_code(&mut reader).await, Some(250 | 251)) {
            catch_all = true;
        }
    }
    let _ = reader.get_mut().write_all(b"QUIT\r\n").await;

    SmtpProbeOutcome {
        code: target_code,
        catch_all,
        reachable: target_code.is_some(),
    }
}

pub struct EmailVerificationService {
    contact_repo: ContactRepo,
}

impl EmailVerificationService {
    pub fn new(db: Database) -> Self {
        Self {
            contact_repo: ContactRepo::new(db),
        }
    }

    /// Multi-stage bounce-risk validation:
    /// 1. RFC syntax check
    /// 2. Disposable domain rejection
    /// 3. Common typo domain check (`gmal.com`, etc.)
    /// 4. Role-based mailbox warning (`info@`, `sales@`, etc.)
    /// 5. Live Hickory DNS MX lookup + RFC 7505 Null MX detection
    /// 6. Safe port-25 SMTP `RCPT TO` bounce & catch-all probe (graceful fallback if ISP blocks port 25)
    pub async fn verify_contact(
        &self,
        contact_id: &str,
        email: &str,
    ) -> DomainResult<EmailVerificationRecord> {
        let normalized = normalize_email(email);
        let (local, domain) = match normalized.split_once('@') {
            Some((l, d)) => (l, d),
            None => ("", ""),
        };
        let role_based = is_role_based(local);
        let typo_fix = suggest_typo_fix(domain);
        let precheck = check_syntax_and_disposable(&normalized);

        let (status, details) = match precheck {
            EmailVerificationStatus::Invalid => (
                EmailVerificationStatus::Invalid,
                serde_json::json!({
                    "syntax": typo_fix.is_some(),
                    "bounce_risk": "certain_bounce",
                    "reason": if typo_fix.is_some() { "domain_typo" } else { "invalid_syntax" },
                    "suggested_typo_fix": typo_fix,
                    "is_role_based": role_based,
                }),
            ),
            EmailVerificationStatus::Disposable => (
                EmailVerificationStatus::Disposable,
                serde_json::json!({
                    "syntax": true,
                    "bounce_risk": "high",
                    "reason": "disposable_domain",
                    "is_role_based": role_based,
                }),
            ),
            _ => {
                let mut mx_host: Option<String> = None;
                let mut null_mx = false;
                let mut dns_unavailable = false;
                match hickory_resolver::TokioAsyncResolver::tokio_from_system_conf() {
                    Ok(resolver) => match resolver.mx_lookup(domain).await {
                        Ok(lookup) => {
                            let mut records: Vec<_> = lookup.iter().collect();
                            records.sort_by_key(|m| m.preference());
                            if let Some(first) = records.first() {
                                let ex = first.exchange().to_string();
                                if first.preference() == 0 && (ex == "." || ex.is_empty()) {
                                    null_mx = true;
                                } else {
                                    mx_host = Some(ex);
                                }
                            }
                        }
                        Err(err) => {
                            if !matches!(
                                err.kind(),
                                hickory_resolver::error::ResolveErrorKind::NoRecordsFound { .. }
                            ) {
                                dns_unavailable = true;
                            }
                        }
                    },
                    Err(_) => {
                        dns_unavailable = true;
                    }
                }

                if null_mx {
                    (
                        EmailVerificationStatus::Invalid,
                        serde_json::json!({
                            "syntax": true,
                            "mx_lookup": false,
                            "null_mx": true,
                            "bounce_risk": "certain_bounce",
                            "reason": "domain_accepts_no_mail_rfc7505",
                            "is_role_based": role_based,
                        }),
                    )
                } else if dns_unavailable {
                    (
                        EmailVerificationStatus::Unverified,
                        serde_json::json!({
                            "syntax": true,
                            "mx_lookup": "unavailable",
                            "bounce_risk": "unknown",
                            "reason": "dns_lookup_unavailable",
                            "is_role_based": role_based,
                        }),
                    )
                } else if let Some(ref mx) = mx_host {
                    let probe = probe_smtp_mailbox(mx, &normalized, domain).await;
                    if probe.reachable {
                        match probe.code {
                            Some(250 | 251) if probe.catch_all => (
                                EmailVerificationStatus::RiskyCatchAll,
                                serde_json::json!({
                                    "syntax": true,
                                    "mx_host": mx,
                                    "smtp_code": probe.code,
                                    "catch_all": true,
                                    "bounce_risk": "medium",
                                    "is_role_based": role_based,
                                }),
                            ),
                            Some(250 | 251) => (
                                EmailVerificationStatus::Verified,
                                serde_json::json!({
                                    "syntax": true,
                                    "mx_host": mx,
                                    "smtp_code": probe.code,
                                    "catch_all": false,
                                    "bounce_risk": if role_based { "medium" } else { "low" },
                                    "is_role_based": role_based,
                                }),
                            ),
                            Some(550 | 551 | 553 | 554) => (
                                EmailVerificationStatus::Invalid,
                                serde_json::json!({
                                    "syntax": true,
                                    "mx_host": mx,
                                    "smtp_code": probe.code,
                                    "bounce_risk": "certain_bounce",
                                    "reason": "smtp_hard_bounce_rejected",
                                    "is_role_based": role_based,
                                }),
                            ),
                            _ => (
                                EmailVerificationStatus::Verified,
                                serde_json::json!({
                                    "syntax": true,
                                    "mx_host": mx,
                                    "smtp_code": probe.code,
                                    "bounce_risk": "medium",
                                    "is_role_based": role_based,
                                }),
                            ),
                        }
                    } else {
                        // Port 25 blocked/timeout — fall back cleanly to MX verification
                        (
                            EmailVerificationStatus::Verified,
                            serde_json::json!({
                                "syntax": true,
                                "mx_host": mx,
                                "smtp_probe": "unreachable_port_25",
                                "bounce_risk": if role_based { "medium" } else { "low" },
                                "is_role_based": role_based,
                            }),
                        )
                    }
                } else {
                    (
                        EmailVerificationStatus::Invalid,
                        serde_json::json!({
                            "syntax": true,
                            "mx_lookup": false,
                            "bounce_risk": "certain_bounce",
                            "reason": "no_mx_record_found",
                            "is_role_based": role_based,
                        }),
                    )
                }
            }
        };

        self.contact_repo
            .record_verification(
                contact_id,
                &normalized,
                status.as_str(),
                "local_syntax_mx_smtp",
                Some(details.to_string()),
            )
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_disposable_typo_and_flags_role() {
        assert_eq!(check_syntax_and_disposable("not-an-email"), EmailVerificationStatus::Invalid);
        assert_eq!(check_syntax_and_disposable("a@mailinator.com"), EmailVerificationStatus::Disposable);
        assert_eq!(check_syntax_and_disposable("alex@gmal.com"), EmailVerificationStatus::Invalid);
        assert_eq!(suggest_typo_fix("gmal.com"), Some("gmail.com"));
        assert!(is_role_based("info"));
        assert!(!is_role_based("maya"));
        assert_eq!(check_syntax_and_disposable("founder@acme.com"), EmailVerificationStatus::Unverified);
    }
}

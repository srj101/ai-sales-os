use database::{ContactRepo, Database};
use domain::{normalize_email, DomainResult, EmailVerificationRecord, EmailVerificationStatus};
use validator::ValidateEmail;

const DISPOSABLE_DOMAINS: &[&str] = &[
    "mailinator.com",
    "tempmail.com",
    "guerrillamail.com",
    "10minutemail.com",
    "throwawaymail.com",
    "yopmail.com",
];

pub fn check_syntax_and_disposable(email: &str) -> EmailVerificationStatus {
    let normalized = normalize_email(email);
    if !normalized.validate_email() {
        return EmailVerificationStatus::Invalid;
    }
    let domain = normalized.split('@').nth(1).unwrap_or("");
    if DISPOSABLE_DOMAINS.contains(&domain) {
        return EmailVerificationStatus::Disposable;
    }
    EmailVerificationStatus::Unverified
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

    pub async fn verify_contact(
        &self,
        contact_id: &str,
        email: &str,
    ) -> DomainResult<EmailVerificationRecord> {
        let normalized = normalize_email(email);
        let precheck = check_syntax_and_disposable(&normalized);
        let (status, details) = match precheck {
            EmailVerificationStatus::Invalid => (
                EmailVerificationStatus::Invalid,
                serde_json::json!({ "reason": "invalid_syntax" }),
            ),
            EmailVerificationStatus::Disposable => (
                EmailVerificationStatus::Disposable,
                serde_json::json!({ "reason": "disposable_domain" }),
            ),
            _ => {
                let domain = normalized.split('@').nth(1).unwrap_or("");
                let mx_ok = match hickory_resolver::TokioAsyncResolver::tokio_from_system_conf() {
                    Ok(resolver) => resolver.mx_lookup(domain).await.is_ok(),
                    Err(_) => false,
                };
                if mx_ok {
                    (
                        EmailVerificationStatus::Verified,
                        serde_json::json!({ "syntax": true, "mx_lookup": true }),
                    )
                } else {
                    (
                        EmailVerificationStatus::Unverified,
                        serde_json::json!({ "syntax": true, "mx_lookup": false }),
                    )
                }
            }
        };
        self.contact_repo
            .record_verification(
                contact_id,
                &normalized,
                status.as_str(),
                "local_syntax_mx",
                Some(details.to_string()),
            )
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_and_disposable_emails() {
        assert_eq!(check_syntax_and_disposable("not-an-email"), EmailVerificationStatus::Invalid);
        assert_eq!(check_syntax_and_disposable("a@mailinator.com"), EmailVerificationStatus::Disposable);
        assert_eq!(check_syntax_and_disposable("founder@acme.com"), EmailVerificationStatus::Unverified);
    }
}

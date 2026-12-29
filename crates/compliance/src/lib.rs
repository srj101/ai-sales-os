use database::{AgencyRepo, ComplianceRepo, Database};
use domain::{
    new_id, now_iso, ConsentRecord, Contact, DomainError, DomainResult, EligibilityCheck,
    Jurisdiction, Suppression,
};

/// Jurisdiction-aware legal eligibility & suppression engine.
/// Verifying an email address NEVER automatically authorizes sending marketing email.
#[derive(Clone)]
pub struct ComplianceService {
    db: Database,
    repo: ComplianceRepo,
}

impl ComplianceService {
    pub fn new(db: Database) -> Self {
        let repo = ComplianceRepo::new(db.clone());
        Self { db, repo }
    }

    /// Returns the user-configured outbound sending policy: `"strict_consent"` (default) or `"b2b_opt_out"`.
    pub async fn get_sending_policy(&self) -> String {
        AgencyRepo::new(self.db.clone())
            .get_setting("sending_policy")
            .await
            .ok()
            .flatten()
            .and_then(|v| v.as_str().map(str::to_string))
            .filter(|s| s == "b2b_opt_out" || s == "strict_consent")
            .unwrap_or_else(|| "strict_consent".into())
    }

    /// Persists the user-configured outbound sending policy and logs an audit entry.
    pub async fn set_sending_policy(&self, policy: &str) -> DomainResult<String> {
        let normalized = match policy.trim().to_ascii_lowercase().as_str() {
            "b2b_opt_out" => "b2b_opt_out",
            "strict_consent" => "strict_consent",
            _ => {
                return Err(DomainError::Validation(
                    "sending_policy must be 'strict_consent' or 'b2b_opt_out'".into(),
                ))
            }
        };
        AgencyRepo::new(self.db.clone())
            .set_setting("sending_policy", serde_json::json!(normalized))
            .await?;
        let _ = self
            .db
            .log_audit(
                "sending_policy_changed",
                Some("settings"),
                None,
                Some(serde_json::json!({ "policy": normalized })),
            )
            .await;
        Ok(normalized.to_string())
    }

    pub async fn add_suppression(
        &self,
        email: &str,
        reason: &str,
        source: Option<&str>,
    ) -> DomainResult<Suppression> {
        let sup = self.repo.add_suppression(email, reason, source).await?;
        let _ = self
            .db
            .log_audit(
                "suppression_added",
                Some("suppression"),
                Some(&sup.id),
                Some(serde_json::json!({ "email": sup.email_normalized, "reason": reason })),
            )
            .await;
        Ok(sup)
    }

    pub async fn list_suppressions(&self, limit: i64) -> DomainResult<Vec<Suppression>> {
        self.repo.list_suppressions(limit).await
    }

    pub async fn record_consent(
        &self,
        contact_id: Option<String>,
        email: String,
        jurisdiction: Option<String>,
        legal_basis: String,
        evidence: String,
        expires_at: Option<String>,
    ) -> DomainResult<ConsentRecord> {
        let rec = ConsentRecord {
            id: new_id(),
            contact_id,
            email,
            jurisdiction,
            legal_basis: Some(legal_basis),
            evidence: Some(evidence),
            recorded_at: now_iso(),
            expires_at,
        };
        self.repo.record_consent(&rec).await
    }

    /// Evaluates whether a contact is legally and technically eligible to receive outbound email.
    pub async fn evaluate_eligibility(
        &self,
        contact: &Contact,
        campaign_id: Option<&str>,
    ) -> DomainResult<EligibilityCheck> {
        let jurisdiction = Jurisdiction::from_country(contact.country.as_deref());
        let email = contact.email.as_deref().unwrap_or("").trim();

        let (result, legal_basis, reason) = if email.is_empty() {
            ("blocked", None, "contact has no email address".to_string())
        } else if self.repo.is_suppressed(email).await? {
            (
                "blocked",
                None,
                "email address is on the suppression list".to_string(),
            )
        } else if contact.email_status.as_deref() != Some("verified") {
            (
                "blocked",
                None,
                format!(
                    "email address is not verified (status: {})",
                    contact.email_status.as_deref().unwrap_or("unverified")
                ),
            )
        } else {
            let consent = self.repo.has_valid_consent(email).await?;
            let policy = self.get_sending_policy().await;
            match (jurisdiction, consent) {
                (_, Some(c)) => (
                    "eligible",
                    c.legal_basis,
                    "valid documented consent or legal basis on file".to_string(),
                ),
                (_, None) if policy == "b2b_opt_out" => (
                    "eligible",
                    Some("b2b_opt_out_policy".to_string()),
                    "user-configured B2B opt-out policy (opt-out footer + suppression enforced; no consent record claimed)".to_string(),
                ),
                (Jurisdiction::UsCanSpam, None) => (
                    "review_required",
                    Some("can_spam_b2b_opt_out".to_string()),
                    "US CAN-SPAM requires sender identity, physical address, and working opt-out; human approval required".to_string(),
                ),
                (Jurisdiction::CanadaCasl | Jurisdiction::AustraliaSpamAct, None) => (
                    "blocked",
                    None,
                    format!(
                        "{} requires documented express or implied consent prior to sending",
                        jurisdiction.as_str()
                    ),
                ),
                (Jurisdiction::UkPecrGdpr | Jurisdiction::EuGdpr, None) => (
                    "blocked",
                    None,
                    format!(
                        "{} requires documented lawful basis / subscriber check before sending",
                        jurisdiction.as_str()
                    ),
                ),
                (Jurisdiction::Other, None) => (
                    "blocked",
                    None,
                    "unknown jurisdiction requires documented legal basis before sending".to_string(),
                ),
            }
        };

        let check = EligibilityCheck {
            id: new_id(),
            contact_id: contact.id.clone(),
            campaign_id: campaign_id.map(str::to_string),
            result: result.to_string(),
            jurisdiction: Some(jurisdiction.as_str().to_string()),
            legal_basis,
            reason: Some(reason),
            checked_at: now_iso(),
        };
        self.repo.record_eligibility_check(&check).await?;
        Ok(check)
    }

    pub async fn ensure_sendable(
        &self,
        contact: &Contact,
        campaign_id: Option<&str>,
    ) -> DomainResult<EligibilityCheck> {
        let check = self.evaluate_eligibility(contact, campaign_id).await?;
        if check.result == "blocked" {
            return Err(DomainError::ComplianceBlocked(
                check.reason.unwrap_or_else(|| "blocked by compliance policy".into()),
            ));
        }
        Ok(check)
    }
}

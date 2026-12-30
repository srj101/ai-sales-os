pub mod composer;
pub mod gmail;
pub mod sendpulse;
pub mod smtp;

pub use composer::*;
pub use gmail::*;
pub use sendpulse::*;
pub use smtp::*;

use async_trait::async_trait;
use compliance::ComplianceService;
use database::{ContactRepo, Database, EmailRepo};
use domain::{
    compute_draft_hash, new_id, now_iso, DomainError, DomainResult, EmailAccount, EmailProvider,
    OutboundEmailPayload, OutboundMessage, SendAttempt, SendOutcome, SendResult,
};
use security::sanitize_email_html;

/// Core approval-first, compliance-guarded, reconciliation-safe email sender service.
pub struct EmailService {
    db: Database,
    email_repo: EmailRepo,
    contact_repo: ContactRepo,
    compliance: ComplianceService,
}

impl EmailService {
    pub fn new(db: Database) -> Self {
        Self {
            email_repo: EmailRepo::new(db.clone()),
            contact_repo: ContactRepo::new(db.clone()),
            compliance: ComplianceService::new(db.clone()),
            db,
        }
    }

    pub async fn upsert_account(&self, account: &EmailAccount) -> DomainResult<()> {
        self.email_repo.upsert_account(account).await
    }

    pub async fn list_accounts(&self) -> DomainResult<Vec<EmailAccount>> {
        self.email_repo.list_accounts().await
    }

    pub async fn create_draft(
        &self,
        campaign_id: Option<String>,
        contact_id: String,
        account_id: String,
        subject: String,
        text_body: String,
        html_body: Option<String>,
    ) -> DomainResult<OutboundMessage> {
        let sanitized_html = html_body.as_deref().map(sanitize_email_html);
        let msg = OutboundMessage {
            id: new_id(),
            campaign_id,
            contact_id,
            account_id,
            subject: Some(subject),
            html_body: sanitized_html,
            text_body: Some(text_body),
            status: "draft".into(),
            approved_version_hash: None,
            approved_at: None,
            scheduled_at: None,
            sent_at: None,
            provider_message_id: None,
            created_at: now_iso(),
        };
        self.email_repo.create_outbound_draft(&msg).await
    }

    pub async fn update_draft(
        &self,
        id: &str,
        subject: &str,
        text_body: &str,
        html_body: Option<&str>,
    ) -> DomainResult<OutboundMessage> {
        let sanitized = html_body.map(sanitize_email_html);
        self.email_repo
            .update_draft_content(id, subject, text_body, sanitized.as_deref())
            .await
    }

    pub async fn approve_draft(&self, id: &str) -> DomainResult<OutboundMessage> {
        let approved = self.email_repo.approve_draft(id).await?;
        let _ = self
            .db
            .log_audit(
                "email_draft_approved",
                Some("outbound_message"),
                Some(id),
                Some(serde_json::json!({ "hash": approved.approved_version_hash })),
            )
            .await;
        Ok(approved)
    }

    /// Executes an approved outbound send through strict pre-send guards:
    /// 1. Global / sending pause check
    /// 2. Draft must be approved AND `approved_version_hash` must match current content
    /// 3. Recipient must pass real-time compliance eligibility (not suppressed, verified, lawful basis)
    /// 4. Send attempt recorded; ambiguous timeouts enter `reconciliation_required` (never blind retry)
    pub async fn send_approved_message(
        &self,
        message_id: &str,
        provider: &dyn EmailProvider,
        paused: bool,
    ) -> DomainResult<SendResult> {
        if paused {
            return Err(DomainError::Paused("sending is paused".into()));
        }

        let msg = self.email_repo.get_outbound(message_id).await?;
        if msg.status == "reconciliation_required" {
            return Err(DomainError::ReconciliationRequired(
                "previous attempt was ambiguous; reconcile before retrying".into(),
            ));
        }

        let approved_hash = msg
            .approved_version_hash
            .as_deref()
            .ok_or_else(|| DomainError::ApprovalRequired("draft has not been approved".into()))?;

        let current_hash = compute_draft_hash(
            msg.subject.as_deref().unwrap_or(""),
            msg.text_body.as_deref().unwrap_or(""),
            msg.html_body.as_deref().unwrap_or(""),
        );
        if approved_hash != current_hash {
            return Err(DomainError::ApprovalRequired(
                "draft content changed after approval; re-approval required".into(),
            ));
        }

        let contact = self.contact_repo.get(&msg.contact_id).await?;
        self.compliance
            .ensure_sendable(&contact, msg.campaign_id.as_deref())
            .await?;

        let account = self.email_repo.get_account(&msg.account_id).await?;
        let attempt_num = self.email_repo.next_send_attempt_number(message_id).await?;
        let attempt_id = new_id();
        self.email_repo
            .record_send_attempt(&SendAttempt {
                id: attempt_id.clone(),
                message_id: message_id.into(),
                attempt_number: attempt_num,
                status: "started".into(),
                started_at: now_iso(),
                completed_at: None,
                provider_response: None,
                error_message: None,
            })
            .await?;

        let (safe_text, safe_html) = composer::ensure_opt_out_footer(
            msg.text_body.as_deref().unwrap_or(""),
            msg.html_body.as_deref(),
            &account.email_address,
        );
        let payload = OutboundEmailPayload {
            from_email: account.email_address,
            to_email: contact.email.unwrap_or_default(),
            reply_to: None,
            subject: msg.subject.unwrap_or_default(),
            text_body: safe_text,
            html_body: safe_html,
            message_id_header: None,
        };

        let result = provider.send(payload).await?;
        match result.status {
            SendOutcome::Accepted => {
                self.email_repo
                    .finish_send_attempt(
                        &attempt_id,
                        "accepted",
                        result.provider_response.as_deref(),
                        None,
                    )
                    .await?;
                self.email_repo
                    .update_outbound_status(
                        message_id,
                        "sent",
                        result.provider_message_id.as_deref(),
                        Some(&now_iso()),
                    )
                    .await?;
                let _ = self
                    .db
                    .log_audit(
                        "email_sent",
                        Some("outbound_message"),
                        Some(message_id),
                        Some(serde_json::json!({ "provider_message_id": result.provider_message_id })),
                    )
                    .await;
            }
            SendOutcome::AmbiguousTimeout => {
                self.email_repo
                    .finish_send_attempt(
                        &attempt_id,
                        "ambiguous_timeout",
                        result.provider_response.as_deref(),
                        Some("timeout during send; requires reconciliation"),
                    )
                    .await?;
                self.email_repo
                    .update_outbound_status(message_id, "reconciliation_required", None, None)
                    .await?;
                return Err(DomainError::ReconciliationRequired(
                    "provider timed out; message marked for reconciliation".into(),
                ));
            }
            SendOutcome::TemporaryFailure => {
                self.email_repo
                    .finish_send_attempt(
                        &attempt_id,
                        "temporary_failure",
                        result.provider_response.as_deref(),
                        Some("temporary provider failure"),
                    )
                    .await?;
                self.email_repo
                    .update_outbound_status(message_id, "retry_wait", None, None)
                    .await?;
            }
            SendOutcome::PermanentFailure => {
                self.email_repo
                    .finish_send_attempt(
                        &attempt_id,
                        "permanent_failure",
                        result.provider_response.as_deref(),
                        Some("permanent provider failure"),
                    )
                    .await?;
                self.email_repo
                    .update_outbound_status(message_id, "failed", None, None)
                    .await?;
            }
        }
        Ok(result)
    }

    pub async fn reconcile_message(
        &self,
        message_id: &str,
        confirmed_sent: bool,
        provider_message_id: Option<&str>,
    ) -> DomainResult<()> {
        if confirmed_sent {
            self.email_repo
                .update_outbound_status(message_id, "sent", provider_message_id, Some(&now_iso()))
                .await
        } else {
            self.email_repo
                .update_outbound_status(message_id, "approved", None, None)
                .await
        }
    }
}

/// Safe dry-run / mock provider for tests and local preview mode.
pub struct MockEmailProvider {
    pub outcome: SendOutcome,
}

#[async_trait]
impl EmailProvider for MockEmailProvider {
    fn name(&self) -> &str {
        "mock"
    }

    async fn send(&self, _message: OutboundEmailPayload) -> DomainResult<SendResult> {
        Ok(SendResult {
            provider_message_id: match self.outcome {
                SendOutcome::Accepted => Some(format!("<mock-{}@local>", new_id())),
                _ => None,
            },
            status: self.outcome,
            provider_response: Some(format!("mock:{:?}", self.outcome)),
        })
    }
}

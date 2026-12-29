pub mod imap;

pub use imap::*;

use ai_engine::classify_reply_heuristic;
use compliance::ComplianceService;
use database::{Database, EmailRepo};
use domain::{DomainResult, EmailThread, InboundMessage, ReplyCategory};
use sequence_engine::SequenceService;

pub struct InboxService {
    email_repo: EmailRepo,
    compliance: ComplianceService,
    sequences: SequenceService,
}

impl InboxService {
    pub fn new(db: Database) -> Self {
        Self {
            email_repo: EmailRepo::new(db.clone()),
            compliance: ComplianceService::new(db.clone()),
            sequences: SequenceService::new(db),
        }
    }

    /// Persists an inbound reply, classifies it, stops active sequences when required,
    /// and automatically suppresses unsubscribes and hard bounces.
    pub async fn ingest_reply(
        &self,
        thread: &EmailThread,
        mut message: InboundMessage,
    ) -> DomainResult<(ReplyCategory, u64)> {
        let (category, confidence) = classify_reply_heuristic(
            message.subject.as_deref().unwrap_or(""),
            message.body_text.as_deref().unwrap_or(""),
        );
        message.classification = Some(category.as_str().to_string());
        message.classification_confidence = Some(confidence);
        message.requires_review = !matches!(category, ReplyCategory::OutOfOffice);

        self.email_repo.upsert_thread(thread).await?;
        self.email_repo.save_inbound(&message).await?;

        let mut stopped = 0u64;
        if let Some(ref contact_id) = thread.contact_id {
            if category.should_stop_sequence() {
                let reason = format!("stopped_{}", category.as_str());
                stopped = self.sequences.stop_for_contact(contact_id, &reason).await?;
            }
        }
        if category.should_suppress() {
            if let Some(ref sender) = message.sender {
                self.compliance
                    .add_suppression(sender, category.as_str(), Some("inbound_reply"))
                    .await?;
            }
        }
        Ok((category, stopped))
    }

    pub async fn list_threads(&self, limit: i64) -> DomainResult<Vec<EmailThread>> {
        self.email_repo.list_threads(limit).await
    }

    pub async fn get_thread_messages(&self, thread_id: &str) -> DomainResult<Vec<InboundMessage>> {
        self.email_repo.list_thread_messages(thread_id).await
    }
}

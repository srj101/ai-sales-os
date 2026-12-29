use database::{Database, EmailRepo};
use domain::{new_id, now_iso, DomainResult, Sequence, SequenceEnrollment, SequenceStep};

#[derive(Clone)]
pub struct SequenceService {
    repo: EmailRepo,
}

impl SequenceService {
    pub fn new(db: Database) -> Self {
        Self {
            repo: EmailRepo::new(db),
        }
    }

    pub async fn create_sequence(&self, campaign_id: &str, name: &str) -> DomainResult<Sequence> {
        let seq = Sequence {
            id: new_id(),
            campaign_id: campaign_id.into(),
            name: name.into(),
            active: false,
            created_at: now_iso(),
        };
        self.repo.create_sequence(&seq).await?;
        Ok(seq)
    }

    pub async fn add_step(
        &self,
        sequence_id: &str,
        step_order: i64,
        action_type: &str,
        delay_seconds: i64,
        configuration_json: Option<String>,
    ) -> DomainResult<SequenceStep> {
        let step = SequenceStep {
            id: new_id(),
            sequence_id: sequence_id.into(),
            step_order,
            action_type: action_type.into(),
            delay_seconds,
            configuration_json,
        };
        self.repo.add_sequence_step(&step).await?;
        Ok(step)
    }

    pub async fn enroll_contact(
        &self,
        sequence_id: &str,
        contact_id: &str,
    ) -> DomainResult<SequenceEnrollment> {
        let now = now_iso();
        let enrollment = SequenceEnrollment {
            id: new_id(),
            sequence_id: sequence_id.into(),
            contact_id: contact_id.into(),
            current_step: 0,
            status: "active".into(),
            next_execution_at: Some(now.clone()),
            created_at: now,
        };
        self.repo.enroll_in_sequence(&enrollment).await?;
        Ok(enrollment)
    }

    pub async fn stop_for_contact(&self, contact_id: &str, reason: &str) -> DomainResult<u64> {
        self.repo.stop_enrollments_for_contact(contact_id, reason).await
    }

    pub async fn list_for_contact(&self, contact_id: &str) -> DomainResult<Vec<SequenceEnrollment>> {
        self.repo.list_enrollments_for_contact(contact_id).await
    }
}

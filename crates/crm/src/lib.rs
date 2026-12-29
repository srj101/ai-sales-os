use database::{CrmRepo, Database};
use domain::{new_id, now_iso, Deal, DealStage, DomainError, DomainResult, Note, Task};

pub struct CrmService {
    repo: CrmRepo,
}

impl CrmService {
    pub fn new(db: Database) -> Self {
        Self {
            repo: CrmRepo::new(db),
        }
    }

    pub async fn create_deal(
        &self,
        company_id: String,
        contact_id: Option<String>,
        title: String,
        value_usd: Option<f64>,
    ) -> DomainResult<Deal> {
        let now = now_iso();
        let deal = Deal {
            id: new_id(),
            company_id,
            contact_id,
            opportunity_id: None,
            title,
            stage: DealStage::NewLead.as_str().into(),
            value_usd,
            probability: Some(0.1),
            expected_close_date: None,
            created_at: now.clone(),
            updated_at: now,
        };
        self.repo.create_deal(&deal).await
    }

    pub async fn list_deals(&self) -> DomainResult<Vec<Deal>> {
        self.repo.list_deals().await
    }

    pub async fn transition_deal_stage(&self, id: &str, target_stage: &str) -> DomainResult<Deal> {
        let deal = self.repo.get_deal(id).await?;
        let current = DealStage::parse(&deal.stage)?;
        let next = DealStage::parse(target_stage)?;
        if !current.can_transition_to(next) {
            return Err(DomainError::InvalidTransition {
                entity: "deal".into(),
                from: current.as_str().into(),
                to: next.as_str().into(),
            });
        }
        self.repo
            .update_deal_stage(id, next.as_str(), &now_iso())
            .await?;
        self.repo.get_deal(id).await
    }

    pub async fn create_task(&self, title: String, entity_type: Option<String>, entity_id: Option<String>) -> DomainResult<Task> {
        let task = Task {
            id: new_id(),
            title,
            description: None,
            entity_type,
            entity_id,
            due_at: None,
            status: "open".into(),
            priority: 3,
            created_at: now_iso(),
        };
        self.repo.create_task(&task).await?;
        Ok(task)
    }

    pub async fn list_tasks(&self) -> DomainResult<Vec<Task>> {
        self.repo.list_tasks().await
    }

    pub async fn add_note(&self, entity_type: String, entity_id: String, content: String) -> DomainResult<Note> {
        let note = Note {
            id: new_id(),
            entity_type,
            entity_id,
            content,
            created_at: now_iso(),
        };
        self.repo.add_note(&note).await?;
        Ok(note)
    }
}

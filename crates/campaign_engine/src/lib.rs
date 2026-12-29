use database::{Database, EmailRepo};
use domain::{new_id, now_iso, Campaign, DomainResult};

pub struct CampaignService {
    db: Database,
    repo: EmailRepo,
}

impl CampaignService {
    pub fn new(db: Database) -> Self {
        Self {
            repo: EmailRepo::new(db.clone()),
            db,
        }
    }

    pub async fn create_campaign(
        &self,
        name: String,
        service_id: Option<String>,
        sender_account_id: Option<String>,
        target_country: Option<String>,
        target_industry: Option<String>,
    ) -> DomainResult<Campaign> {
        let now = now_iso();
        let c = Campaign {
            id: new_id(),
            name,
            status: "draft".into(),
            service_id,
            sender_account_id,
            target_country,
            target_industry,
            settings_json: None,
            created_at: now.clone(),
            updated_at: now,
        };
        self.repo.create_campaign(&c).await?;
        Ok(c)
    }

    pub async fn list_campaigns(&self) -> DomainResult<Vec<Campaign>> {
        self.repo.list_campaigns().await
    }

    pub async fn approve_campaign(&self, id: &str) -> DomainResult<()> {
        self.repo.update_campaign_status(id, "active").await?;
        let _ = self
            .db
            .log_audit("campaign_approved", Some("campaign"), Some(id), None)
            .await;
        Ok(())
    }

    pub async fn pause_campaign(&self, id: &str) -> DomainResult<()> {
        self.repo.update_campaign_status(id, "paused").await?;
        let _ = self
            .db
            .log_audit("campaign_paused", Some("campaign"), Some(id), None)
            .await;
        Ok(())
    }
}

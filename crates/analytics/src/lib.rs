use database::{AgencyRepo, Database};
use domain::{ActivityFeedItem, CampaignMetric, DashboardSummary, DomainResult, PipelineMetric};

pub struct AnalyticsService {
    agency_repo: AgencyRepo,
}

impl AnalyticsService {
    pub fn new(db: Database) -> Self {
        Self {
            agency_repo: AgencyRepo::new(db),
        }
    }

    pub async fn dashboard_summary(
        &self,
        global_paused: bool,
        sending_paused: bool,
    ) -> DomainResult<DashboardSummary> {
        self.agency_repo
            .dashboard_summary(global_paused, sending_paused)
            .await
    }

    pub async fn activity_feed(&self, limit: i64) -> DomainResult<Vec<ActivityFeedItem>> {
        self.agency_repo.activity_feed(limit).await
    }

    pub async fn pipeline_metrics(&self) -> DomainResult<Vec<PipelineMetric>> {
        self.agency_repo.pipeline_metrics().await
    }

    pub async fn campaign_metrics(&self) -> DomainResult<Vec<CampaignMetric>> {
        self.agency_repo.campaign_metrics().await
    }
}

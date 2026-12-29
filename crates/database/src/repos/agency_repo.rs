use crate::{map_sqlx_err, Database};
use domain::{
    new_id, now_iso, ActivityFeedItem, AiProviderConfig, CampaignMetric, DashboardSummary,
    DomainResult, PipelineMetric, ServiceOffering,
};
use sqlx::Row;

#[derive(Clone)]
pub struct AgencyRepo {
    db: Database,
}

impl AgencyRepo {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    /// Seeds the 6 default software & AI service categories on first launch.
    pub async fn seed_default_services(&self) -> DomainResult<()> {
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM services")
            .fetch_one(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        if count > 0 {
            return Ok(());
        }
        let now = now_iso();
        let defaults = [
            ("AI Agents & Business Process Automation", "ai_agents_automation", "Automate repetitive workflows, onboarding, support triage, and internal operations."),
            ("Custom Software & SaaS Development", "custom_software_saas", "End-to-end web platforms, internal tools, and multi-tenant SaaS products."),
            ("Website & Mobile Application Development", "web_mobile_apps", "Fast, modern marketing sites, web apps, and cross-platform mobile applications."),
            ("AI Integration & LLM-Powered Systems", "ai_integration_llm", "RAG pipelines, copilots, classification engines, and structured extraction inside existing software."),
            ("Data Engineering, APIs & Integrations", "data_engineering_apis", "Reliable ETL pipelines, webhook bridges, CRM/ERP integrations, and API modernization."),
            ("Web Scraping, Data Collection & Analytics", "web_scraping_analytics", "Compliant public data pipelines, competitive monitoring, and reporting dashboards."),
        ];
        for (name, category, desc) in defaults {
            sqlx::query(
                "INSERT INTO services (id, name, category, description, active, created_at)
                 VALUES (?, ?, ?, ?, 1, ?)",
            )
            .bind(new_id())
            .bind(name)
            .bind(category)
            .bind(desc)
            .bind(&now)
            .execute(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        }
        Ok(())
    }

    pub async fn list_services(&self) -> DomainResult<Vec<ServiceOffering>> {
        let rows = sqlx::query("SELECT * FROM services WHERE active = 1 ORDER BY name ASC")
            .fetch_all(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        Ok(rows
            .iter()
            .map(|r| ServiceOffering {
                id: r.get("id"),
                name: r.get("name"),
                category: r.get("category"),
                description: r.get("description"),
                ideal_customer_profile: r.get("ideal_customer_profile"),
                pricing_guidance: r.get("pricing_guidance"),
                proof_points_json: r.get("proof_points_json"),
                active: r.get::<i64, _>("active") != 0,
                created_at: r.get("created_at"),
            })
            .collect())
    }

    pub async fn list_ai_providers(&self) -> DomainResult<Vec<AiProviderConfig>> {
        let rows = sqlx::query("SELECT * FROM ai_provider_configs ORDER BY name ASC")
            .fetch_all(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        Ok(rows
            .iter()
            .map(|r| AiProviderConfig {
                id: r.get("id"),
                name: r.get("name"),
                provider_type: r.get("provider_type"),
                base_url: r.get("base_url"),
                default_model: r.get("default_model"),
                keychain_reference: r.get("keychain_reference"),
                is_local: r.get::<i64, _>("is_local") != 0,
                enabled: r.get::<i64, _>("enabled") != 0,
                created_at: r.get("created_at"),
            })
            .collect())
    }

    pub async fn dashboard_summary(
        &self,
        global_paused: bool,
        sending_paused: bool,
    ) -> DomainResult<DashboardSummary> {
        let pool = self.db.pool();
        let new_leads: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM companies")
            .fetch_one(pool)
            .await
            .map_err(map_sqlx_err)?;
        let companies_researched: i64 =
            sqlx::query_scalar("SELECT COUNT(DISTINCT company_id) FROM research_reports WHERE status = 'completed'")
                .fetch_one(pool)
                .await
                .map_err(map_sqlx_err)?;
        let qualified_opportunities: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM opportunities WHERE status IN ('qualified', 'approved')")
                .fetch_one(pool)
                .await
                .map_err(map_sqlx_err)?;
        let pending_approvals: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM outbound_messages WHERE status = 'draft'")
                .fetch_one(pool)
                .await
                .map_err(map_sqlx_err)?;
        let emails_sent: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM outbound_messages WHERE status = 'sent'")
                .fetch_one(pool)
                .await
                .map_err(map_sqlx_err)?;
        let replies_received: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM inbound_messages")
            .fetch_one(pool)
            .await
            .map_err(map_sqlx_err)?;
        let positive_replies: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM inbound_messages WHERE classification IN ('interested', 'meeting_request')",
        )
        .fetch_one(pool)
        .await
        .map_err(map_sqlx_err)?;
        let meetings_booked: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM meetings")
            .fetch_one(pool)
            .await
            .map_err(map_sqlx_err)?;
        let active_campaigns: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM campaigns WHERE status = 'active'")
                .fetch_one(pool)
                .await
                .map_err(map_sqlx_err)?;
        let failed_jobs: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM jobs WHERE status = 'dead_letter'")
                .fetch_one(pool)
                .await
                .map_err(map_sqlx_err)?;
        let email_accounts_ready: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM email_accounts WHERE status = 'ready'")
                .fetch_one(pool)
                .await
                .map_err(map_sqlx_err)?;
        let email_accounts_total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM email_accounts")
            .fetch_one(pool)
            .await
            .map_err(map_sqlx_err)?;
        let suppressed_contacts: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM suppressions")
            .fetch_one(pool)
            .await
            .map_err(map_sqlx_err)?;

        Ok(DashboardSummary {
            new_leads,
            companies_researched,
            qualified_opportunities,
            pending_approvals,
            emails_sent,
            replies_received,
            positive_replies,
            meetings_booked,
            active_campaigns,
            failed_jobs,
            email_accounts_ready,
            email_accounts_total,
            suppressed_contacts,
            global_paused,
            sending_paused,
        })
    }

    pub async fn activity_feed(&self, limit: i64) -> DomainResult<Vec<ActivityFeedItem>> {
        let rows = sqlx::query("SELECT * FROM audit_logs ORDER BY created_at DESC LIMIT ?")
            .bind(limit)
            .fetch_all(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        Ok(rows
            .iter()
            .map(|r| ActivityFeedItem {
                id: r.get("id"),
                action: r.get("action"),
                entity_type: r.get("entity_type"),
                entity_id: r.get("entity_id"),
                details_json: r.get("details_json"),
                created_at: r.get("created_at"),
            })
            .collect())
    }

    pub async fn pipeline_metrics(&self) -> DomainResult<Vec<PipelineMetric>> {
        let rows = sqlx::query(
            "SELECT stage, COUNT(*) AS deal_count, COALESCE(SUM(value_usd), 0.0) AS total_value
             FROM deals GROUP BY stage",
        )
        .fetch_all(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(rows
            .iter()
            .map(|r| PipelineMetric {
                stage: r.get("stage"),
                deal_count: r.get("deal_count"),
                total_value_usd: r.get("total_value"),
            })
            .collect())
    }

    pub async fn campaign_metrics(&self) -> DomainResult<Vec<CampaignMetric>> {
        let rows = sqlx::query(
            "SELECT c.id, c.name,
                (SELECT COUNT(*) FROM campaign_targets t WHERE t.campaign_id = c.id) AS targets_count,
                (SELECT COUNT(*) FROM outbound_messages m WHERE m.campaign_id = c.id AND m.status = 'sent') AS sent_count,
                (SELECT COUNT(*) FROM outbound_messages m WHERE m.campaign_id = c.id AND m.status = 'bounced') AS bounced_count,
                (SELECT COUNT(*) FROM inbound_messages i JOIN email_threads th ON i.thread_id = th.id
                 JOIN outbound_messages m ON m.contact_id = th.contact_id AND m.campaign_id = c.id) AS reply_count
             FROM campaigns c ORDER BY c.updated_at DESC",
        )
        .fetch_all(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(rows
            .iter()
            .map(|r| CampaignMetric {
                campaign_id: r.get("id"),
                name: r.get("name"),
                targets_count: r.get("targets_count"),
                sent_count: r.get("sent_count"),
                bounced_count: r.get("bounced_count"),
                reply_count: r.get("reply_count"),
            })
            .collect())
    }
}

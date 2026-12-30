use crate::{map_sqlx_err, Database};
use domain::{
    new_id, now_iso, ActivityFeedItem, AgencyProfile, AiProviderConfig, CampaignMetric,
    DashboardSummary, DiscoveryRun, DiscoverySource, DomainResult, PipelineMetric, ServiceOffering,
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

    pub async fn get_agency_profile(&self) -> DomainResult<Option<AgencyProfile>> {
        let row = sqlx::query("SELECT * FROM agency_profiles ORDER BY updated_at DESC LIMIT 1")
            .fetch_optional(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        Ok(row.map(|r| AgencyProfile {
            id: r.get("id"),
            name: r.get("name"),
            website: r.get("website"),
            description: r.get("description"),
            positioning: r.get("positioning"),
            created_at: r.get("created_at"),
            updated_at: r.get("updated_at"),
        }))
    }

    pub async fn upsert_agency_profile(&self, profile: &AgencyProfile) -> DomainResult<()> {
        sqlx::query(
            "INSERT INTO agency_profiles (id, name, website, description, positioning, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                website = excluded.website,
                description = excluded.description,
                positioning = excluded.positioning,
                updated_at = excluded.updated_at",
        )
        .bind(&profile.id)
        .bind(&profile.name)
        .bind(&profile.website)
        .bind(&profile.description)
        .bind(&profile.positioning)
        .bind(&profile.created_at)
        .bind(&profile.updated_at)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn update_service(
        &self,
        id: &str,
        description: Option<&str>,
        ideal_customer_profile: Option<&str>,
        pricing_guidance: Option<&str>,
        proof_points_json: Option<&str>,
    ) -> DomainResult<()> {
        sqlx::query(
            "UPDATE services SET
                description = ?,
                ideal_customer_profile = ?,
                pricing_guidance = ?,
                proof_points_json = ?
             WHERE id = ?",
        )
        .bind(description)
        .bind(ideal_customer_profile)
        .bind(pricing_guidance)
        .bind(proof_points_json)
        .bind(id)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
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

    pub async fn upsert_ai_provider(&self, cfg: &AiProviderConfig) -> DomainResult<()> {
        sqlx::query(
            "INSERT INTO ai_provider_configs (
                id, name, provider_type, base_url, default_model, keychain_reference,
                is_local, enabled, created_at
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                provider_type = excluded.provider_type,
                base_url = excluded.base_url,
                default_model = excluded.default_model,
                keychain_reference = COALESCE(excluded.keychain_reference, ai_provider_configs.keychain_reference),
                is_local = excluded.is_local,
                enabled = excluded.enabled",
        )
        .bind(&cfg.id)
        .bind(&cfg.name)
        .bind(&cfg.provider_type)
        .bind(&cfg.base_url)
        .bind(&cfg.default_model)
        .bind(&cfg.keychain_reference)
        .bind(cfg.is_local as i64)
        .bind(cfg.enabled as i64)
        .bind(&cfg.created_at)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn delete_ai_provider(&self, id: &str) -> DomainResult<()> {
        sqlx::query("DELETE FROM ai_provider_configs WHERE id = ?")
            .bind(id)
            .execute(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn set_setting(&self, key: &str, value: serde_json::Value) -> DomainResult<()> {
        sqlx::query(
            "INSERT INTO app_settings (key, value_json, updated_at) VALUES (?, ?, ?)
             ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
        )
        .bind(key)
        .bind(value.to_string())
        .bind(now_iso())
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn get_setting(&self, key: &str) -> DomainResult<Option<serde_json::Value>> {
        let raw: Option<String> = sqlx::query_scalar("SELECT value_json FROM app_settings WHERE key = ?")
            .bind(key)
            .fetch_optional(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        Ok(raw.and_then(|s| serde_json::from_str(&s).ok()))
    }

    pub async fn save_discovery_run(&self, run: &DiscoveryRun) -> DomainResult<()> {
        sqlx::query(
            "INSERT INTO discovery_runs (id, source_id, status, started_at, completed_at, records_found, records_imported, error_message)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(id) DO UPDATE SET
                status = excluded.status,
                completed_at = excluded.completed_at,
                records_found = excluded.records_found,
                records_imported = excluded.records_imported,
                error_message = excluded.error_message",
        )
        .bind(&run.id)
        .bind(&run.source_id)
        .bind(&run.status)
        .bind(&run.started_at)
        .bind(&run.completed_at)
        .bind(run.records_found)
        .bind(run.records_imported)
        .bind(&run.error_message)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn list_discovery_runs(&self, limit: i64) -> DomainResult<Vec<DiscoveryRun>> {
        let rows = sqlx::query("SELECT * FROM discovery_runs ORDER BY started_at DESC LIMIT ?")
            .bind(limit)
            .fetch_all(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        Ok(rows
            .iter()
            .map(|r| DiscoveryRun {
                id: r.get("id"),
                source_id: r.get("source_id"),
                status: r.get("status"),
                started_at: r.get("started_at"),
                completed_at: r.get("completed_at"),
                records_found: r.get("records_found"),
                records_imported: r.get("records_imported"),
                error_message: r.get("error_message"),
            })
            .collect())
    }

    /// Seeds the built-in global discovery sources (free zero-key APIs plus Reddit/Quora/Startup
    /// intent sources) using `INSERT OR IGNORE` so both new and existing installs get new sources
    /// without duplicating or overriding user preferences.
    pub async fn seed_default_discovery_sources(&self) -> DomainResult<()> {
        let now = now_iso();
        let defaults = [
            (
                "src-osm-global",
                "OpenStreetMap Global Businesses (Free · No Key)",
                "osm_overpass",
                serde_json::json!({ "limit": 25, "auto_research": true, "min_quality_score": 40 }).to_string(),
            ),
            (
                "src-hn-global",
                "Hacker News Startups — Show HN (Free · No Key)",
                "hn_algolia",
                serde_json::json!({ "limit": 25, "auto_research": true, "min_quality_score": 40 }).to_string(),
            ),
            (
                "src-wikidata-global",
                "Wikidata Global Software Companies (Free · No Key)",
                "wikidata_companies",
                serde_json::json!({ "limit": 25, "auto_research": true, "min_quality_score": 40 }).to_string(),
            ),
            (
                "src-github-orgs",
                "GitHub Public Tech Orgs (Free · Optional Token)",
                "github_orgs",
                serde_json::json!({ "limit": 10, "auto_research": true, "min_quality_score": 40 }).to_string(),
            ),
            (
                "src-reddit-intent",
                "Reddit High-Intent Business Leads (Free / Serper)",
                "reddit_intent",
                serde_json::json!({ "limit": 20, "auto_research": true, "min_quality_score": 40 }).to_string(),
            ),
            (
                "src-quora-forums",
                "Quora & Business Forums Intent (Serper)",
                "quora_forums",
                serde_json::json!({ "limit": 15, "auto_research": true, "min_quality_score": 40 }).to_string(),
            ),
            (
                "src-indiehackers-ph",
                "Indie Hackers, Product Hunt & YC Startups (Serper)",
                "indiehackers_ph",
                serde_json::json!({ "limit": 15, "auto_research": true, "min_quality_score": 40 }).to_string(),
            ),
        ];
        for (id, name, source_type, cfg) in defaults {
            sqlx::query(
                "INSERT OR IGNORE INTO discovery_sources (id, name, source_type, configuration_json, enabled, created_at)
                 VALUES (?, ?, ?, ?, 1, ?)",
            )
            .bind(id)
            .bind(name)
            .bind(source_type)
            .bind(cfg)
            .bind(&now)
            .execute(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        }
        Ok(())
    }

    pub async fn upsert_discovery_source(&self, src: &DiscoverySource) -> DomainResult<()> {
        sqlx::query(
            "INSERT INTO discovery_sources (id, name, source_type, configuration_json, enabled, last_run_at, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                source_type = excluded.source_type,
                configuration_json = excluded.configuration_json,
                enabled = excluded.enabled",
        )
        .bind(&src.id)
        .bind(&src.name)
        .bind(&src.source_type)
        .bind(&src.configuration_json)
        .bind(src.enabled as i64)
        .bind(&src.last_run_at)
        .bind(&src.created_at)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn list_discovery_sources(&self) -> DomainResult<Vec<DiscoverySource>> {
        let rows = sqlx::query("SELECT * FROM discovery_sources ORDER BY created_at DESC")
            .fetch_all(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        Ok(rows
            .iter()
            .map(|r| DiscoverySource {
                id: r.get("id"),
                name: r.get("name"),
                source_type: r.get("source_type"),
                configuration_json: r.get("configuration_json"),
                enabled: r.get::<i64, _>("enabled") != 0,
                last_run_at: r.get("last_run_at"),
                created_at: r.get("created_at"),
            })
            .collect())
    }

    pub async fn set_discovery_source_enabled(&self, id: &str, enabled: bool) -> DomainResult<()> {
        sqlx::query("UPDATE discovery_sources SET enabled = ? WHERE id = ?")
            .bind(enabled as i64)
            .bind(id)
            .execute(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn touch_discovery_source_last_run(&self, id: &str) -> DomainResult<()> {
        sqlx::query("UPDATE discovery_sources SET last_run_at = ? WHERE id = ?")
            .bind(now_iso())
            .bind(id)
            .execute(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn delete_discovery_source(&self, id: &str) -> DomainResult<()> {
        sqlx::query("DELETE FROM discovery_sources WHERE id = ?")
            .bind(id)
            .execute(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        Ok(())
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

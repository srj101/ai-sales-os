use analytics::AnalyticsService;
use asset_manager::AssetManagerService;
use async_trait::async_trait;
use campaign_engine::CampaignService;
use company_intelligence::CompanyIntelligenceService;
use compliance::ComplianceService;
use contact_intelligence::ContactIntelligenceService;
use crm::CrmService;
use database::{AgencyRepo, CompanyRepo, ContactRepo, Database, JobRepo};
use discovery::DiscoveryService;
use domain::{
    new_id, now_iso, ActivityFeedItem, Campaign, CampaignMetric, Company, ConsentRecord, Contact,
    DashboardSummary, Deal, DnsCheck, DomainRecord, DomainResult, EligibilityCheck, EmailAccount,
    EmailThread, EmailVerificationRecord, InboundMessage, Job, Opportunity, OutboundMessage,
    PipelineMetric, ResearchReport, SecretStore, ServiceOffering, Suppression, SystemHealth, Task,
    WorkerStatusSnapshot,
};
use domain_health::DomainHealthService;
use email_engine::EmailService;
use email_verification::EmailVerificationService;
use inbox_engine::InboxService;
use infrastructure::{AppConfig, AppPaths};
use job_engine::{job_types, JobHandler, JobSupervisor};
use notifications::{events, EventBus};
use opportunity_engine::OpportunityService;
use security::{InMemorySecretStore, MacOsKeychainStore};
use sequence_engine::SequenceService;
use std::sync::Arc;
use std::time::Instant;

/// Central application orchestration facade used by Tauri commands and end-to-end tests.
pub struct AppServices {
    pub db: Database,
    pub paths: AppPaths,
    pub config: AppConfig,
    pub bus: EventBus,
    pub supervisor: Arc<JobSupervisor>,
    pub secrets: Arc<dyn SecretStore>,
    pub company_repo: CompanyRepo,
    pub contact_repo: ContactRepo,
    pub job_repo: JobRepo,
    pub agency_repo: AgencyRepo,
    pub discovery: DiscoveryService,
    pub company_intel: CompanyIntelligenceService,
    pub opportunities: OpportunityService,
    pub contacts: ContactIntelligenceService,
    pub verification: EmailVerificationService,
    pub compliance: ComplianceService,
    pub domain_health: DomainHealthService,
    pub email: EmailService,
    pub campaigns: CampaignService,
    pub sequences: SequenceService,
    pub inbox: InboxService,
    pub crm: CrmService,
    pub assets: AssetManagerService,
    pub analytics: AnalyticsService,
    started_at: Instant,
}

struct ResearchJobHandler {
    intel_db: Database,
    bus: EventBus,
}

#[async_trait]
impl JobHandler for ResearchJobHandler {
    async fn execute(&self, job: &Job) -> DomainResult<()> {
        let payload: serde_json::Value = serde_json::from_str(&job.payload_json)
            .map_err(|e| domain::DomainError::Validation(e.to_string()))?;
        let company_id = payload["company_id"]
            .as_str()
            .ok_or_else(|| domain::DomainError::Validation("missing company_id".into()))?;
        let service = CompanyIntelligenceService::new(self.intel_db.clone())?;
        self.bus.emit(
            events::RESEARCH_PROGRESS,
            serde_json::json!({ "company_id": company_id, "stage": "crawling" }),
        );
        let report = service.research_company(company_id).await?;
        self.bus.emit(
            events::RESEARCH_COMPLETED,
            serde_json::json!({ "company_id": company_id, "report_id": report.id }),
        );
        Ok(())
    }
}

struct VerificationJobHandler {
    db: Database,
}

#[async_trait]
impl JobHandler for VerificationJobHandler {
    async fn execute(&self, job: &Job) -> DomainResult<()> {
        let payload: serde_json::Value = serde_json::from_str(&job.payload_json)
            .map_err(|e| domain::DomainError::Validation(e.to_string()))?;
        let contact_id = payload["contact_id"]
            .as_str()
            .ok_or_else(|| domain::DomainError::Validation("missing contact_id".into()))?;
        let email = payload["email"]
            .as_str()
            .ok_or_else(|| domain::DomainError::Validation("missing email".into()))?;
        let svc = EmailVerificationService::new(self.db.clone());
        svc.verify_contact(contact_id, email).await?;
        Ok(())
    }
}

impl AppServices {
    /// Boots the production desktop backend using macOS Application Support & macOS Keychain.
    pub async fn boot_production() -> DomainResult<Self> {
        let paths = AppPaths::macos_default()?;
        paths.ensure_dirs()?;
        let config = AppConfig::load_or_default(&paths.config_dir.join("config.toml"));
        let db = Database::open_path(&paths.database_file).await?;
        let secrets: Arc<dyn SecretStore> = Arc::new(MacOsKeychainStore::default_service());
        Self::build(db, paths, config, secrets).await
    }

    /// Boots an isolated in-memory backend (used for automated tests and dry-runs).
    pub async fn boot_in_memory(paths: AppPaths) -> DomainResult<Self> {
        let config = AppConfig::default();
        let db = Database::open_in_memory().await?;
        let secrets: Arc<dyn SecretStore> = Arc::new(InMemorySecretStore::new());
        Self::build(db, paths, config, secrets).await
    }

    async fn build(
        db: Database,
        paths: AppPaths,
        config: AppConfig,
        secrets: Arc<dyn SecretStore>,
    ) -> DomainResult<Self> {
        let agency_repo = AgencyRepo::new(db.clone());
        agency_repo.seed_default_services().await?;

        let bus = EventBus::new(512);
        let mut supervisor = JobSupervisor::new(db.clone(), bus.clone(), config.workers.clone());
        supervisor.register_handler(
            job_types::JOB_RESEARCH,
            Arc::new(ResearchJobHandler {
                intel_db: db.clone(),
                bus: bus.clone(),
            }),
        );
        supervisor.register_handler(
            job_types::JOB_VERIFICATION,
            Arc::new(VerificationJobHandler { db: db.clone() }),
        );
        let supervisor = Arc::new(supervisor);
        supervisor.start().await?;

        Ok(Self {
            company_repo: CompanyRepo::new(db.clone()),
            contact_repo: ContactRepo::new(db.clone()),
            job_repo: JobRepo::new(db.clone()),
            agency_repo,
            discovery: DiscoveryService::new(db.clone()),
            company_intel: CompanyIntelligenceService::new(db.clone())?,
            opportunities: OpportunityService::new(db.clone()),
            contacts: ContactIntelligenceService::new(db.clone()),
            verification: EmailVerificationService::new(db.clone()),
            compliance: ComplianceService::new(db.clone()),
            domain_health: DomainHealthService::new(db.clone()),
            email: EmailService::new(db.clone()),
            campaigns: CampaignService::new(db.clone()),
            sequences: SequenceService::new(db.clone()),
            inbox: InboxService::new(db.clone()),
            crm: CrmService::new(db.clone()),
            assets: AssetManagerService::new(db.clone()),
            analytics: AnalyticsService::new(db.clone()),
            db,
            paths,
            config,
            bus,
            supervisor,
            secrets,
            started_at: Instant::now(),
        })
    }

    pub async fn shutdown(&self) {
        let _ = self.supervisor.shutdown().await;
        self.db.checkpoint_and_close().await;
    }

    // --- High-level use cases invoked by Tauri commands ---

    pub async fn get_dashboard_summary(&self) -> DomainResult<DashboardSummary> {
        self.analytics
            .dashboard_summary(
                self.supervisor.is_global_paused(),
                self.supervisor.is_sending_paused(),
            )
            .await
    }

    pub async fn get_activity_feed(&self, limit: i64) -> DomainResult<Vec<ActivityFeedItem>> {
        self.analytics.activity_feed(limit).await
    }

    pub async fn get_system_health(&self) -> DomainResult<SystemHealth> {
        let wal = self.db.is_wal_mode().await.unwrap_or(false);
        Ok(SystemHealth {
            database_ok: true,
            wal_mode: wal,
            app_data_dir: self.paths.root.display().to_string(),
            memory_budget_gb: self.config.memory_budget_gb,
            workers_running: self.supervisor.is_running(),
            global_paused: self.supervisor.is_global_paused(),
            sending_paused: self.supervisor.is_sending_paused(),
            local_ai_enabled: self.config.local_ai_enabled,
            uptime_seconds: self.started_at.elapsed().as_secs(),
        })
    }

    pub async fn list_services(&self) -> DomainResult<Vec<ServiceOffering>> {
        self.agency_repo.list_services().await
    }

    pub async fn import_companies_csv(&self, csv_content: &str) -> DomainResult<(usize, usize)> {
        let res = self.discovery.import_csv(csv_content).await?;
        let _ = self
            .db
            .log_audit(
                "companies_csv_imported",
                Some("discovery"),
                None,
                Some(serde_json::json!({ "created": res.0, "deduplicated": res.1 })),
            )
            .await;
        Ok(res)
    }

    pub async fn list_companies(&self, limit: i64, offset: i64) -> DomainResult<Vec<Company>> {
        self.company_repo.list(limit, offset).await
    }

    pub async fn get_company(&self, id: &str) -> DomainResult<Company> {
        self.company_repo.get(id).await
    }

    pub async fn search_companies(&self, query: &str, limit: i64) -> DomainResult<Vec<Company>> {
        self.company_repo.search_fts(query, limit).await
    }

    pub async fn merge_companies(&self, canonical_id: &str, duplicate_id: &str) -> DomainResult<Company> {
        self.company_repo.merge(canonical_id, duplicate_id).await
    }

    pub async fn start_company_research(&self, company_id: &str) -> DomainResult<String> {
        let (job, _) = self
            .supervisor
            .enqueue(
                job_types::JOB_RESEARCH,
                serde_json::json!({ "company_id": company_id }),
                3,
                3,
                Some(&format!("research:{company_id}")),
            )
            .await?;
        Ok(job.id)
    }

    pub async fn get_research_report(&self, company_id: &str) -> DomainResult<Option<ResearchReport>> {
        self.company_intel.latest_report(company_id).await
    }

    pub async fn list_opportunities(&self, limit: i64) -> DomainResult<Vec<Opportunity>> {
        self.opportunities.list(limit).await
    }

    pub async fn approve_opportunity(&self, id: &str) -> DomainResult<()> {
        self.opportunities.approve(id).await
    }

    pub async fn list_contacts(&self, company_id: Option<&str>, limit: i64) -> DomainResult<Vec<Contact>> {
        self.contacts.list_contacts(company_id, limit).await
    }

    pub async fn verify_contact_email(&self, contact_id: &str, email: &str) -> DomainResult<EmailVerificationRecord> {
        self.verification.verify_contact(contact_id, email).await
    }

    pub async fn check_contact_eligibility(
        &self,
        contact_id: &str,
        campaign_id: Option<&str>,
    ) -> DomainResult<EligibilityCheck> {
        let contact = self.contact_repo.get(contact_id).await?;
        self.compliance
            .evaluate_eligibility(&contact, campaign_id)
            .await
    }

    pub async fn add_suppression(&self, email: &str, reason: &str) -> DomainResult<Suppression> {
        self.compliance
            .add_suppression(email, reason, Some("manual"))
            .await
    }

    pub async fn list_suppressions(&self, limit: i64) -> DomainResult<Vec<Suppression>> {
        self.compliance.list_suppressions(limit).await
    }

    pub async fn record_consent(
        &self,
        contact_id: Option<String>,
        email: String,
        jurisdiction: Option<String>,
        legal_basis: String,
        evidence: String,
    ) -> DomainResult<ConsentRecord> {
        self.compliance
            .record_consent(contact_id, email, jurisdiction, legal_basis, evidence, None)
            .await
    }

    pub async fn list_email_accounts(&self) -> DomainResult<Vec<EmailAccount>> {
        self.email.list_accounts().await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn connect_smtp(
        &self,
        email_address: String,
        smtp_host: String,
        smtp_port: i64,
        imap_host: Option<String>,
        imap_port: Option<i64>,
        password: String,
        daily_limit: Option<i64>,
    ) -> DomainResult<EmailAccount> {
        let id = new_id();
        let kc_ref = format!("email/{id}");
        self.secrets.set_secret(&kc_ref, &password)?;
        let acct = EmailAccount {
            id,
            email_address,
            provider_type: "smtp_imap".into(),
            auth_type: "password_keychain".into(),
            keychain_reference: Some(kc_ref),
            smtp_host: Some(smtp_host),
            smtp_port: Some(smtp_port),
            imap_host,
            imap_port,
            status: "configured".into(),
            daily_limit,
            last_successful_send: None,
            last_sync_at: None,
            created_at: now_iso(),
        };
        self.email.upsert_account(&acct).await?;
        let _ = self
            .db
            .log_audit(
                "email_account_connected",
                Some("email_account"),
                Some(&acct.id),
                Some(serde_json::json!({ "email": acct.email_address, "provider": "smtp_imap" })),
            )
            .await;
        Ok(acct)
    }

    pub async fn add_domain(&self, domain_name: &str) -> DomainResult<DomainRecord> {
        self.domain_health.add_domain(domain_name).await
    }

    pub async fn list_domains(&self) -> DomainResult<Vec<DomainRecord>> {
        self.domain_health.list_domains().await
    }

    pub async fn check_domain_dns(&self, domain_id: &str, domain_name: &str, selector: &str) -> DomainResult<Vec<DnsCheck>> {
        self.domain_health
            .check_domain_dns(domain_id, domain_name, selector)
            .await
    }

    pub async fn create_campaign(&self, name: String, service_id: Option<String>) -> DomainResult<Campaign> {
        self.campaigns
            .create_campaign(name, service_id, None, None, None)
            .await
    }

    pub async fn list_campaigns(&self) -> DomainResult<Vec<Campaign>> {
        self.campaigns.list_campaigns().await
    }

    pub async fn approve_campaign(&self, id: &str) -> DomainResult<()> {
        self.campaigns.approve_campaign(id).await?;
        self.bus.emit(
            events::CAMPAIGN_STATUS_CHANGED,
            serde_json::json!({ "campaign_id": id, "status": "active" }),
        );
        Ok(())
    }

    pub async fn pause_campaign(&self, id: &str) -> DomainResult<()> {
        self.campaigns.pause_campaign(id).await?;
        self.bus.emit(
            events::CAMPAIGN_STATUS_CHANGED,
            serde_json::json!({ "campaign_id": id, "status": "paused" }),
        );
        Ok(())
    }

    pub async fn approve_email_draft(&self, id: &str) -> DomainResult<OutboundMessage> {
        let msg = self.email.approve_draft(id).await?;
        self.bus.emit(
            events::EMAIL_APPROVED,
            serde_json::json!({ "message_id": id, "hash": msg.approved_version_hash }),
        );
        Ok(msg)
    }

    pub async fn list_threads(&self, limit: i64) -> DomainResult<Vec<EmailThread>> {
        self.inbox.list_threads(limit).await
    }

    pub async fn get_thread_messages(&self, thread_id: &str) -> DomainResult<Vec<InboundMessage>> {
        self.inbox.get_thread_messages(thread_id).await
    }

    pub async fn create_deal(
        &self,
        company_id: String,
        contact_id: Option<String>,
        title: String,
        value_usd: Option<f64>,
    ) -> DomainResult<Deal> {
        self.crm.create_deal(company_id, contact_id, title, value_usd).await
    }

    pub async fn list_deals(&self) -> DomainResult<Vec<Deal>> {
        self.crm.list_deals().await
    }

    pub async fn update_deal_stage(&self, id: &str, stage: &str) -> DomainResult<Deal> {
        self.crm.transition_deal_stage(id, stage).await
    }

    pub async fn list_tasks(&self) -> DomainResult<Vec<Task>> {
        self.crm.list_tasks().await
    }

    pub async fn create_task(&self, title: String) -> DomainResult<Task> {
        self.crm.create_task(title, None, None).await
    }

    pub async fn list_jobs(&self, limit: i64) -> DomainResult<Vec<Job>> {
        self.job_repo.list(limit).await
    }

    pub async fn retry_job(&self, id: &str) -> DomainResult<()> {
        self.job_repo.retry_manual(id).await
    }

    pub async fn cancel_job(&self, id: &str) -> DomainResult<()> {
        self.job_repo.cancel(id).await
    }

    pub async fn get_worker_status(&self) -> DomainResult<WorkerStatusSnapshot> {
        self.supervisor.status_snapshot().await
    }

    pub async fn get_campaign_metrics(&self) -> DomainResult<Vec<CampaignMetric>> {
        self.analytics.campaign_metrics().await
    }

    pub async fn get_pipeline_metrics(&self) -> DomainResult<Vec<PipelineMetric>> {
        self.analytics.pipeline_metrics().await
    }
}

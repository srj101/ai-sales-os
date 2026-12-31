mod ai_triage_agents;
mod enrichment_agent;
mod export_sync;
pub use export_sync::*;
mod postgres_sync;
pub use postgres_sync::*;
mod website_sync;
pub use website_sync::*;
mod google_calendar;
pub use google_calendar::*;
mod outreach_autopilot;
pub use outreach_autopilot::*;
use analytics::AnalyticsService;
use asset_manager::AssetManagerService;
use async_trait::async_trait;
use campaign_engine::CampaignService;
use company_intelligence::{CompanyIntelligenceService, ExternalEnrichmentConfig};
use compliance::ComplianceService;
use contact_intelligence::ContactIntelligenceService;
use crawler::{PlaywrightSidecar, WebCrawler};
use crm::CrmService;
pub use ai_engine::GeneratedEmailDraft;
pub use database::CuratedLead;
use database::{AgencyRepo, CompanyRepo, ContactRepo, CrmRepo, Database, EmailRepo, JobRepo, ResearchRepo};
use discovery::{
    discover_github_orgs, discover_hn_algolia, discover_indiehackers_ph, discover_osm_overpass,
    discover_quora_forums_intent, discover_reddit_intent, discover_wikidata_companies,
    next_market_and_industry, parse_xlsx_companies, score_lead_quality, BraveSearchProvider,
    DiscoveryService, GooglePlacesProvider, GoogleSearchCseProvider, LeadQualityPolicy,
    MarketLocation, PublicJsonFeedProvider, SerperSearchProvider,
};
use domain::{
    new_id, now_iso, ActivityFeedItem, AgencyProfile, AiProviderConfig, Asset, Campaign,
    CampaignMetric, Company, ConsentRecord, Contact, DashboardSummary, Deal, DiscoveryRequest,
    DiscoveryRun, DiscoverySource, DnsCheck, DomainError, DomainRecord, DomainResult,
    EligibilityCheck, EmailAccount, EmailTemplate, EmailThread, EmailVerificationRecord,
    InboundMessage, Job, Meeting, Note, Opportunity, OutboundMessage, PipelineMetric, ReplyCategory,
    ResearchEvidence, ResearchReport, SecretStore, SendResult, Sequence, SequenceEnrollment,
    SequenceStep, ServiceOffering, Suppression, SystemHealth, Task, WorkerStatusSnapshot,
};
use domain_health::DomainHealthService;
use email_engine::{
    build_video_thumbnail_html, check_email_content, exchange_auth_code, generate_gmail_pkce,
    open_browser_url, render_merge_fields, run_gmail_browser_oauth, ContentCheckResult,
    EmailService, GmailApiProvider, PkceChallenge, SendPulseEmailProvider, SmtpConfig,
    SmtpEmailProvider,
};
use email_verification::EmailVerificationService;
use inbox_engine::{ImapConfig, ImapSyncClient, InboxService};
use infrastructure::{sample_macos_memory, AppConfig, AppPaths};
use job_engine::{job_types, JobHandler, JobSupervisor};
use notifications::{events, EventBus};
use opportunity_engine::OpportunityService;
use security::{InMemorySecretStore, MacOsKeychainStore};
use sequence_engine::SequenceService;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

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
    pub email_repo: EmailRepo,
    pub research_repo: ResearchRepo,
    pub crm_repo: CrmRepo,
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
    local_ai_enabled: Arc<AtomicBool>,
    discovery_interval_secs: Arc<AtomicU64>,
    discovery_cursor: Arc<AtomicU64>,
    discovery_regions: Arc<RwLock<Vec<String>>>,
    ollama_child: Arc<tokio::sync::Mutex<Option<std::process::Child>>>,
    started_at: Instant,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct OllamaStatus {
    pub installed: bool,
    pub binary_path: Option<String>,
    pub running: bool,
    pub managed_by_app: bool,
    pub models: Vec<String>,
    pub auto_start_enabled: bool,
}

pub fn find_ollama_binary() -> Option<std::path::PathBuf> {
    for candidate in ["/opt/homebrew/bin/ollama", "/usr/local/bin/ollama"] {
        let p = std::path::PathBuf::from(candidate);
        if p.exists() {
            return Some(p);
        }
    }
    if let Ok(path_env) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_env) {
            let p = dir.join("ollama");
            if p.exists() {
                return Some(p);
            }
        }
    }
    None
}

pub async fn probe_ollama_models() -> Option<Vec<String>> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_millis(900))
        .build()
        .ok()?;
    let resp = client
        .get("http://127.0.0.1:11434/api/tags")
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let body: serde_json::Value = resp.json().await.ok()?;
    let models = body["models"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|m| m.get("name").and_then(|v| v.as_str()).map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    Some(models)
}

/// Non-blocking macOS Keychain lookup offloaded to `spawn_blocking` with a timeout,
/// so a waiting `SecurityAgent` prompt can never freeze Tokio worker threads.
async fn get_secret_nonblocking(
    secrets: &Arc<dyn SecretStore>,
    reference: &str,
) -> Option<String> {
    let store = secrets.clone();
    let r = reference.to_string();
    match tokio::time::timeout(
        Duration::from_secs(6),
        tokio::task::spawn_blocking(move || store.get_secret(&r)),
    )
    .await
    {
        Ok(Ok(Ok(val))) => val,
        Ok(Ok(Err(e))) => {
            tracing::warn!(reference = reference, error = %e, "keychain lookup error");
            None
        }
        Ok(Err(e)) => {
            tracing::warn!(reference = reference, error = %e, "keychain blocking task error");
            None
        }
        Err(_) => {
            tracing::warn!(
                reference = reference,
                "keychain lookup timed out (approve SecurityAgent prompt or re-save key in Settings)"
            );
            None
        }
    }
}

async fn build_enrichment_config(
    db: &Database,
    secrets: &Arc<dyn SecretStore>,
    local_ai_enabled: bool,
) -> ExternalEnrichmentConfig {
    let agency_repo = AgencyRepo::new(db.clone());
    let mut cloud_llm = None;
    if let Ok(providers) = agency_repo.list_ai_providers().await {
        for p in providers.into_iter().filter(|p| p.enabled && !p.is_local) {
            let Some(ref kc_ref) = p.keychain_reference else { continue };
            let Some(key) = get_secret_nonblocking(secrets, kc_ref)
                .await
                .filter(|k| !k.trim().is_empty())
            else {
                continue;
            };
            let base_url = p
                .base_url
                .clone()
                .unwrap_or_else(|| "https://api.openai.com/v1".into());
            let model = p
                .default_model
                .clone()
                .unwrap_or_else(|| "qwen/qwen3.8-27b".into());
            cloud_llm = Some((p.name, base_url, key, model));
            break;
        }
    }

    let mut serper_api_key = None;
    if let Ok(sources) = agency_repo.list_discovery_sources().await {
        for s in sources
            .into_iter()
            .filter(|s| s.enabled && s.source_type == "serper_search")
        {
            let kc_ref = s
                .configuration_json
                .as_deref()
                .and_then(|raw| serde_json::from_str::<serde_json::Value>(raw).ok())
                .and_then(|v| v["keychain_reference"].as_str().map(str::to_string));
            if let Some(ref r) = kc_ref {
                if let Some(key) = get_secret_nonblocking(secrets, r)
                    .await
                    .filter(|k| !k.trim().is_empty())
                {
                    serper_api_key = Some(key);
                    break;
                }
            }
        }
    }

    let mem = sample_macos_memory();
    ExternalEnrichmentConfig {
        cloud_llm,
        serper_api_key,
        allow_local_ollama: local_ai_enabled && !mem.should_throttle_local_ai(),
    }
}

struct DiscoveryJobHandler {
    db: Database,
    secrets: Arc<dyn SecretStore>,
    bus: EventBus,
    cursor: Arc<AtomicU64>,
    regions: Arc<RwLock<Vec<String>>>,
}

#[async_trait]
impl JobHandler for DiscoveryJobHandler {
    async fn execute(&self, job: &Job) -> DomainResult<()> {
        let payload: serde_json::Value = serde_json::from_str(&job.payload_json)
            .map_err(|e| DomainError::Validation(e.to_string()))?;
        let source_id = payload["source_id"].as_str();
        let agency_repo = AgencyRepo::new(self.db.clone());
        let discovery_svc = DiscoveryService::new(self.db.clone());

        let sources = agency_repo.list_discovery_sources().await?;
        let Some(source) = source_id.and_then(|id| sources.into_iter().find(|s| s.id == id)) else {
            return Err(DomainError::NotFound {
                entity: "discovery_source".into(),
                id: source_id.unwrap_or("unknown").into(),
            });
        };
        if !source.enabled {
            return Ok(());
        }

        let cfg: serde_json::Value = source
            .configuration_json
            .as_deref()
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_default();

        // Pick next global rotating market (city/state/country + industry) and persist cursor so restarts advance cleanly!
        let cur = self.cursor.fetch_add(1, Ordering::SeqCst);
        let _ = database::AgencyRepo::new(self.db.clone())
            .set_setting("discovery_cursor", serde_json::json!(cur + 1))
            .await;
        let enabled_regions = self
            .regions
            .read()
            .map(|g| g.clone())
            .unwrap_or_else(|_| vec!["all".into()]);
        let (market, rotated_industry) = next_market_and_industry(cur, &enabled_regions);
        let query = cfg["query"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| rotated_industry.clone());
        let location = cfg["location"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| market.display_label());
        let limit = cfg["limit"].as_u64().unwrap_or(12).clamp(1, 25) as usize;
        let auto_research = cfg["auto_research"].as_bool().unwrap_or(true);

        let emit_progress = |stage: &str, message: String| {
            self.bus.emit(
                events::DISCOVERY_PROGRESS,
                serde_json::json!({
                    "source": source.name,
                    "source_type": source.source_type,
                    "market": location,
                    "query": query,
                    "stage": stage,
                    "message": message,
                }),
            );
        };

        emit_progress(
            "fetching",
            format!("Querying {} for \"{}\" in {}...", source.source_type, query, location),
        );

        let started = now_iso();
        let discovered = match source.source_type.as_str() {
            "osm_overpass" => discover_osm_overpass(&market, limit).await?,
            "hn_algolia" => discover_hn_algolia(&query, limit).await?,
            "reddit_intent" => {
                let serper_key = build_enrichment_config(&self.db, &self.secrets, false)
                    .await
                    .serper_api_key;
                discover_reddit_intent(&query, serper_key.as_deref(), limit).await?
            }
            "quora_forums" => {
                let serper_key = build_enrichment_config(&self.db, &self.secrets, false)
                    .await
                    .serper_api_key;
                discover_quora_forums_intent(&query, serper_key.as_deref(), limit).await?
            }
            "indiehackers_ph" => {
                let serper_key = build_enrichment_config(&self.db, &self.secrets, false)
                    .await
                    .serper_api_key;
                discover_indiehackers_ph(&query, serper_key.as_deref(), limit).await?
            }
            "wikidata_companies" => {
                let country_name = match market.country.as_str() {
                    "US" => "United States",
                    "UK" => "United Kingdom",
                    "DE" => "Germany",
                    "FR" => "France",
                    "NL" => "Netherlands",
                    "CA" => "Canada",
                    "AU" => "Australia",
                    "NZ" => "New Zealand",
                    "SG" => "Singapore",
                    "JP" => "Japan",
                    "KR" => "South Korea",
                    "IN" => "India",
                    "AE" => "United Arab Emirates",
                    "SA" => "Saudi Arabia",
                    "SE" => "Sweden",
                    "NO" => "Norway",
                    "DK" => "Denmark",
                    "FI" => "Finland",
                    "CH" => "Switzerland",
                    "ES" => "Spain",
                    "IT" => "Italy",
                    "PL" => "Poland",
                    "PT" => "Portugal",
                    "BR" => "Brazil",
                    "MX" => "Mexico",
                    "BD" => "Bangladesh",
                    "IE" => "Ireland",
                    "BE" => "Belgium",
                    "AT" => "Austria",
                    "MY" => "Malaysia",
                    "ID" => "Indonesia",
                    "TH" => "Thailand",
                    "AR" => "Argentina",
                    "CO" => "Colombia",
                    "CL" => "Chile",
                    "QA" => "Qatar",
                    other => other,
                };
                discover_wikidata_companies(country_name, limit).await?
            }
            "github_orgs" => {
                let token = match cfg["keychain_reference"].as_str() {
                    Some(r) => get_secret_nonblocking(&self.secrets, r).await,
                    None => None,
                };
                discover_github_orgs(&query, Some(&market.country), token.as_deref(), limit).await?
            }
            "google_places" => {
                let daily_cap = cfg["daily_request_cap"].as_u64().unwrap_or(25);
                let monthly_cap = cfg["monthly_request_cap"].as_u64().unwrap_or(800);
                match reserve_metered_discovery_quota(&self.db, &source.id, daily_cap, monthly_cap).await {
                    Ok((d, m)) => {
                        emit_progress(
                            "quota_ok",
                            format!("Google Places free-tier usage: {d}/{daily_cap} today · {m}/{monthly_cap} this month"),
                        );
                    }
                    Err(msg) => {
                        emit_progress("quota_guard", msg);
                        return Ok(());
                    }
                }
                let kc_ref = cfg["keychain_reference"].as_str().ok_or_else(|| {
                    DomainError::Security("google_places source missing keychain_reference".into())
                })?;
                let api_key = get_secret_nonblocking(&self.secrets, kc_ref)
                    .await
                    .ok_or_else(|| {
                        DomainError::Security(format!("missing or locked API key in Keychain for '{kc_ref}'"))
                    })?;
                let provider = GooglePlacesProvider::new(api_key);
                <GooglePlacesProvider as domain::DiscoveryProvider>::discover(
                    &provider,
                    DiscoveryRequest {
                        source_id: Some(source.id.clone()),
                        query: query.clone(),
                        location: Some(location.clone()),
                        limit,
                    },
                )
                .await?
            }
            "google_custom_search" => {
                let daily_cap = cfg["daily_request_cap"].as_u64().unwrap_or(90);
                let monthly_cap = cfg["monthly_request_cap"].as_u64().unwrap_or(2700);
                match reserve_metered_discovery_quota(&self.db, &source.id, daily_cap, monthly_cap).await {
                    Ok((d, m)) => {
                        emit_progress(
                            "quota_ok",
                            format!("Google CSE free-tier usage: {d}/{daily_cap} today · {m}/{monthly_cap} this month"),
                        );
                    }
                    Err(msg) => {
                        emit_progress("quota_guard", msg);
                        return Ok(());
                    }
                }
                let kc_ref = cfg["keychain_reference"].as_str().ok_or_else(|| {
                    DomainError::Security("google_custom_search missing keychain_reference".into())
                })?;
                let cx = cfg["search_engine_id"].as_str().ok_or_else(|| {
                    DomainError::Validation("google_custom_search missing search_engine_id".into())
                })?;
                let api_key = get_secret_nonblocking(&self.secrets, kc_ref)
                    .await
                    .ok_or_else(|| {
                        DomainError::Security(format!("missing or locked API key in Keychain for '{kc_ref}'"))
                    })?;
                let sq = discovery::next_syntax_query(&query, &location);
                emit_progress("syntax", format!("Smart Google CSE [{}]: {}", sq.angle, sq.query));
                let provider = GoogleSearchCseProvider::new(api_key, cx.to_string());
                <GoogleSearchCseProvider as domain::DiscoveryProvider>::discover(
                    &provider,
                    DiscoveryRequest {
                        source_id: Some(source.id.clone()),
                        query: sq.query,
                        location: None,
                        limit,
                    },
                )
                .await?
            }
            "brave_search" => {
                let daily_cap = cfg["daily_request_cap"].as_u64().unwrap_or(60);
                let monthly_cap = cfg["monthly_request_cap"].as_u64().unwrap_or(1800);
                match reserve_metered_discovery_quota(&self.db, &source.id, daily_cap, monthly_cap).await {
                    Ok((d, m)) => {
                        emit_progress(
                            "quota_ok",
                            format!("Brave Search free-tier usage: {d}/{daily_cap} today · {m}/{monthly_cap} this month"),
                        );
                    }
                    Err(msg) => {
                        emit_progress("quota_guard", msg);
                        return Ok(());
                    }
                }
                let kc_ref = cfg["keychain_reference"].as_str().ok_or_else(|| {
                    DomainError::Security("brave_search missing keychain_reference".into())
                })?;
                let api_key = get_secret_nonblocking(&self.secrets, kc_ref)
                    .await
                    .ok_or_else(|| {
                        DomainError::Security(format!("missing or locked API key in Keychain for '{kc_ref}'"))
                    })?;
                let sq = discovery::next_syntax_query(&query, &location);
                emit_progress("syntax", format!("Smart Brave Search [{}]: {}", sq.angle, sq.query));
                let provider = BraveSearchProvider::new(api_key);
                <BraveSearchProvider as domain::DiscoveryProvider>::discover(
                    &provider,
                    DiscoveryRequest {
                        source_id: Some(source.id.clone()),
                        query: sq.query,
                        location: None,
                        limit,
                    },
                )
                .await?
            }
            "serper_search" => {
                let kc_ref = cfg["keychain_reference"].as_str().ok_or_else(|| {
                    DomainError::Security("serper_search missing keychain_reference".into())
                })?;
                let api_key = get_secret_nonblocking(&self.secrets, kc_ref)
                    .await
                    .ok_or_else(|| {
                        DomainError::Security(format!(
                            "missing or locked Keychain secret for '{kc_ref}' (approve SecurityAgent prompt or re-save key in Settings)"
                        ))
                    })?;
                let provider = SerperSearchProvider::new(api_key);
                <SerperSearchProvider as domain::DiscoveryProvider>::discover(
                    &provider,
                    DiscoveryRequest {
                        source_id: Some(source.id.clone()),
                        query: query.clone(),
                        location: Some(location.clone()),
                        limit,
                    },
                )
                .await?
            }
            "public_json_feed" => {
                let feed_url = cfg["url"].as_str().ok_or_else(|| {
                    DomainError::Validation("public_json_feed source missing 'url'".into())
                })?;
                let provider = PublicJsonFeedProvider::new(feed_url);
                <PublicJsonFeedProvider as domain::DiscoveryProvider>::discover(
                    &provider,
                    DiscoveryRequest {
                        source_id: Some(source.id.clone()),
                        query: query.clone(),
                        location: Some(location.clone()),
                        limit,
                    },
                )
                .await?
            }
            "public_directory_page" => {
                let page_url = cfg["url"].as_str().ok_or_else(|| {
                    DomainError::Validation("public_directory_page source missing 'url'".into())
                })?;
                let crawler = WebCrawler::default_mac()?;
                let page = crawler.fetch_page(page_url).await?;
                let mut seen = std::collections::HashSet::new();
                page.links
                    .into_iter()
                    .filter_map(|link| {
                        let dom = domain::normalize_domain(&link)?;
                        if !seen.insert(dom.clone()) {
                            return None;
                        }
                        Some(domain::DiscoveredCompany {
                            name: dom.split('.').next().unwrap_or(&dom).to_string(),
                            website: Some(format!("https://{dom}")),
                            description: page.meta_description.clone(),
                            industry: cfg["industry"].as_str().map(str::to_string),
                            country: Some(market.country.clone()),
                            city: Some(market.city.clone()),
                            employee_range: None,
                            source_url: Some(page_url.to_string()),
                            source_type: "public_directory_page".into(),
                            evidence_json: None,
                        })
                    })
                    .take(limit)
                    .collect()
            }
            other => {
                return Err(DomainError::Validation(format!(
                    "unsupported discovery source_type: '{other}'"
                )));
            }
        };

        let found = discovered.len();
        emit_progress(
            "parsed",
            format!("Fetched {found} raw candidate(s) from {} in {}.", source.source_type, location),
        );

        let policy = LeadQualityPolicy {
            min_score: cfg["min_quality_score"].as_f64().unwrap_or(40.0),
            require_website: true,
            preferred_industries: cfg["preferred_industries"]
                .as_array()
                .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
                .unwrap_or_default(),
            target_countries: cfg["target_countries"]
                .as_array()
                .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
                .unwrap_or_default(),
        };

        let sample_reject = discovered
            .iter()
            .find_map(|d| {
                let qa = score_lead_quality(d, &policy);
                if !qa.accepted {
                    Some(format!("{} ({})", d.name, qa.reasons.join(", ")))
                } else {
                    None
                }
            });

        let (companies, created, dedup, rejected) = discovery_svc
            .ingest_quality_batch(&discovered, Some(&source.id), &policy)
            .await?;

        if rejected > 0 {
            emit_progress(
                "quality_filtered",
                format!(
                    "Quality Gate filtered {rejected} low-fit/platform lead(s){}.",
                    sample_reject.map(|s| format!(" — e.g. {s}")).unwrap_or_default()
                ),
            );
        }

        let sample_saved: Vec<String> = companies
            .iter()
            .take(3)
            .map(|c| format!("{} ({:.0})", c.name, c.lead_score))
            .collect();

        emit_progress(
            "saved",
            format!(
                "Saved {created} new + {dedup} merged from {location}{}.",
                if sample_saved.is_empty() {
                    String::new()
                } else {
                    format!(" — {}", sample_saved.join(", "))
                }
            ),
        );

        let _ = agency_repo.touch_discovery_source_last_run(&source.id).await;
        let run = DiscoveryRun {
            id: new_id(),
            source_id: Some(source.id.clone()),
            status: "completed".into(),
            started_at: Some(started),
            completed_at: Some(now_iso()),
            records_found: found as i64,
            records_imported: created as i64,
            error_message: if rejected > 0 {
                Some(format!("filtered out {rejected} low-quality/platform records"))
            } else {
                None
            },
        };
        let _ = agency_repo.save_discovery_run(&run).await;

        if auto_research && !companies.is_empty() {
            let job_repo = JobRepo::new(self.db.clone());
            let mut queued_r = 0usize;
            for c in &companies {
                if let Ok((_, true)) = job_repo
                    .enqueue(
                        job_types::JOB_RESEARCH,
                        serde_json::json!({ "company_id": c.id }),
                        5,
                        3,
                        Some(&format!("research:{}", c.id)),
                    )
                    .await
                {
                    queued_r += 1;
                }
            }
            if queued_r > 0 {
                emit_progress(
                    "research_queued",
                    format!("Queued {queued_r} new company website(s) for evidence research."),
                );
            }
        }

        self.bus.emit(
            events::DISCOVERY_COMPANY_FOUND,
            serde_json::json!({
                "source": source.name,
                "market": location,
                "found": found,
                "created": created,
                "deduplicated": dedup,
                "rejected": rejected
            }),
        );
        Ok(())
    }
}

struct ResearchJobHandler {
    intel_db: Database,
    secrets: Arc<dyn SecretStore>,
    local_ai_enabled: Arc<AtomicBool>,
    bus: EventBus,
}

#[async_trait]
impl JobHandler for ResearchJobHandler {
    async fn execute(&self, job: &Job) -> DomainResult<()> {
        let payload: serde_json::Value = serde_json::from_str(&job.payload_json)
            .map_err(|e| DomainError::Validation(e.to_string()))?;
        let company_id = payload["company_id"]
            .as_str()
            .ok_or_else(|| DomainError::Validation("missing company_id".into()))?;
        let service = CompanyIntelligenceService::new(self.intel_db.clone())?;
        self.bus.emit(
            events::RESEARCH_PROGRESS,
            serde_json::json!({ "company_id": company_id, "stage": "crawling" }),
        );
        let cfg = build_enrichment_config(
            &self.intel_db,
            &self.secrets,
            self.local_ai_enabled.load(Ordering::SeqCst),
        )
        .await;
        let report = service.research_company_with_config(company_id, cfg).await?;

        // Automatically queue email bounce verification + legal eligibility check for all new contacts
        let contact_repo = ContactRepo::new(self.intel_db.clone());
        let job_repo = JobRepo::new(self.intel_db.clone());
        if let Ok(contacts) = contact_repo.list(Some(company_id), 25).await {
            for ct in contacts {
                if let Some(ref em) = ct.email {
                    if !em.trim().is_empty()
                        && ct.email_status.as_deref().unwrap_or("unverified") == "unverified"
                    {
                        let idem = format!("verify:{}:{}", ct.id, em.to_ascii_lowercase());
                        let _ = job_repo
                            .enqueue(
                                job_types::JOB_VERIFICATION,
                                serde_json::json!({ "contact_id": ct.id, "email": em }),
                                4,
                                3,
                                Some(&idem),
                            )
                            .await;
                    }
                }
            }
        }

        self.bus.emit(
            events::RESEARCH_COMPLETED,
            serde_json::json!({ "company_id": company_id, "report_id": report.id }),
        );
        Ok(())
    }
}

struct VerificationJobHandler {
    db: Database,
    bus: EventBus,
}

#[async_trait]
impl JobHandler for VerificationJobHandler {
    async fn execute(&self, job: &Job) -> DomainResult<()> {
        let payload: serde_json::Value = serde_json::from_str(&job.payload_json)
            .map_err(|e| DomainError::Validation(e.to_string()))?;
        let contact_id = payload["contact_id"]
            .as_str()
            .ok_or_else(|| DomainError::Validation("missing contact_id".into()))?;
        let email = payload["email"]
            .as_str()
            .ok_or_else(|| DomainError::Validation("missing email".into()))?;
        let svc = EmailVerificationService::new(self.db.clone());
        let ver = svc.verify_contact(contact_id, email).await?;

        // Automatically run jurisdiction-aware legal eligibility check right after email verification
        let contact_repo = ContactRepo::new(self.db.clone());
        let compliance = ComplianceService::new(self.db.clone());
        let mut elig_result = "unknown".to_string();
        if let Ok(updated_contact) = contact_repo.get(contact_id).await {
            if let Ok(check) = compliance.evaluate_eligibility(&updated_contact, None).await {
                elig_result = check.result;
            }
        }
        self.bus.emit(
            events::JOB_PROGRESS,
            serde_json::json!({
                "stage": "verified_and_checked",
                "contact_id": contact_id,
                "email": email,
                "email_status": ver.status,
                "eligibility": elig_result
            }),
        );
        Ok(())
    }
}

struct DomainHealthJobHandler {
    db: Database,
}

#[async_trait]
impl JobHandler for DomainHealthJobHandler {
    async fn execute(&self, job: &Job) -> DomainResult<()> {
        let payload: serde_json::Value = serde_json::from_str(&job.payload_json)
            .map_err(|e| DomainError::Validation(e.to_string()))?;
        let domain_id = payload["domain_id"]
            .as_str()
            .ok_or_else(|| DomainError::Validation("missing domain_id".into()))?;
        let domain_name = payload["domain_name"]
            .as_str()
            .ok_or_else(|| DomainError::Validation("missing domain_name".into()))?;
        let selector = payload["selector"].as_str().unwrap_or("default");
        let svc = DomainHealthService::new(self.db.clone());
        svc.check_domain_dns(domain_id, domain_name, selector).await?;
        Ok(())
    }
}

struct EmailSendJobHandler {
    db: Database,
    secrets: Arc<dyn SecretStore>,
    bus: EventBus,
}

#[async_trait]
impl JobHandler for EmailSendJobHandler {
    async fn execute(&self, job: &Job) -> DomainResult<()> {
        let payload: serde_json::Value = serde_json::from_str(&job.payload_json)
            .map_err(|e| DomainError::Validation(e.to_string()))?;
        let message_id = payload["message_id"]
            .as_str()
            .ok_or_else(|| DomainError::Validation("missing message_id".into()))?;
        let email_repo = EmailRepo::new(self.db.clone());
        let msg = email_repo.get_outbound(message_id).await?;
        let acct = email_repo.get_account(&msg.account_id).await?;
        let kc_ref = acct
            .keychain_reference
            .ok_or_else(|| DomainError::Security("email account missing Keychain reference".into()))?;
        let email_svc = EmailService::new(self.db.clone());
        let result = if acct.provider_type == "gmail_oauth" {
            let provider = GmailApiProvider::from_secret_store(&kc_ref, self.secrets.as_ref())?;
            email_svc.send_approved_message(message_id, &provider, false).await?
        } else if acct.provider_type == "sendpulse_api" {
            let provider = SendPulseEmailProvider::from_secret_store(
                &kc_ref,
                None,
                self.secrets.as_ref(),
            )?;
            email_svc.send_approved_message(message_id, &provider, false).await?
        } else {
            let host = acct
                .smtp_host
                .ok_or_else(|| DomainError::Validation("account missing smtp_host".into()))?;
            let port = acct.smtp_port.unwrap_or(587) as u16;
            let cfg = SmtpConfig::from_account(host, port, acct.email_address, kc_ref);
            let provider = SmtpEmailProvider::from_secret_store(cfg, self.secrets.as_ref())?;
            email_svc.send_approved_message(message_id, &provider, false).await?
        };
        self.bus.emit(
            events::EMAIL_SENT,
            serde_json::json!({ "message_id": message_id, "provider_message_id": result.provider_message_id }),
        );
        Ok(())
    }
}

impl AppServices {
    pub async fn boot_production() -> DomainResult<Self> {
        let paths = AppPaths::macos_default()?;
        paths.ensure_dirs()?;
        let config = AppConfig::load_or_default(&paths.config_dir.join("config.toml"));
        let db = Database::open_path(&paths.database_file).await?;
        let secrets: Arc<dyn SecretStore> = Arc::new(MacOsKeychainStore::default_service());
        Self::build(db, paths, config, secrets, true).await
    }

    pub async fn boot_in_memory(paths: AppPaths) -> DomainResult<Self> {
        let config = AppConfig::default();
        let db = Database::open_in_memory().await?;
        let secrets: Arc<dyn SecretStore> = Arc::new(InMemorySecretStore::new());
        Self::build(db, paths, config, secrets, false).await
    }

    async fn build(
        db: Database,
        paths: AppPaths,
        config: AppConfig,
        secrets: Arc<dyn SecretStore>,
        allow_ollama_autostart: bool,
    ) -> DomainResult<Self> {
        let agency_repo = AgencyRepo::new(db.clone());
        agency_repo.seed_default_services().await?;
        agency_repo.seed_default_discovery_sources().await?;

        let saved_local_ai = agency_repo
            .get_setting("local_ai_enabled")
            .await
            .ok()
            .flatten()
            .and_then(|v| v.as_bool())
            .unwrap_or_else(|| allow_ollama_autostart && find_ollama_binary().is_some());
        let local_ai_enabled = Arc::new(AtomicBool::new(saved_local_ai));
        let ollama_child = Arc::new(tokio::sync::Mutex::new(None));

        let saved_cursor = agency_repo
            .get_setting("discovery_cursor")
            .await
            .ok()
            .flatten()
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        let saved_regions: Vec<String> = agency_repo
            .get_setting("discovery_regions")
            .await
            .ok()
            .flatten()
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_else(|| vec!["all".into()]);
        let discovery_cursor = Arc::new(AtomicU64::new(saved_cursor));
        let discovery_regions = Arc::new(RwLock::new(saved_regions));

        let bus = EventBus::new(512);
        let mut supervisor = JobSupervisor::new(db.clone(), bus.clone(), config.workers.clone());
        supervisor.register_handler(
            job_types::JOB_RESEARCH,
            Arc::new(ResearchJobHandler {
                intel_db: db.clone(),
                secrets: secrets.clone(),
                local_ai_enabled: local_ai_enabled.clone(),
                bus: bus.clone(),
            }),
        );
        supervisor.register_handler(
            job_types::JOB_VERIFICATION,
            Arc::new(VerificationJobHandler {
                db: db.clone(),
                bus: bus.clone(),
            }),
        );
        supervisor.register_handler(
            job_types::JOB_DOMAIN_HEALTH,
            Arc::new(DomainHealthJobHandler { db: db.clone() }),
        );
        supervisor.register_handler(
            job_types::JOB_EMAIL_SEND,
            Arc::new(EmailSendJobHandler {
                db: db.clone(),
                secrets: secrets.clone(),
                bus: bus.clone(),
            }),
        );
        supervisor.register_handler(
            job_types::JOB_DISCOVERY,
            Arc::new(DiscoveryJobHandler {
                db: db.clone(),
                secrets: secrets.clone(),
                bus: bus.clone(),
                cursor: discovery_cursor.clone(),
                regions: discovery_regions.clone(),
            }),
        );
        let supervisor = Arc::new(supervisor);
        supervisor.start().await?;

        let saved_interval = agency_repo
            .get_setting("discovery_interval_secs")
            .await
            .ok()
            .flatten()
            .and_then(|v| v.as_u64())
            .unwrap_or(900) // Polite 15-min default to avoid 403/429 rate limits
            .max(120);
        let discovery_interval_secs = Arc::new(AtomicU64::new(saved_interval));

        // Continuous app-open-only lead discovery + auto-verification + legal compliance sweep
        // + automated sequence runner + periodic IMAP inbox sync + daily local backup.
        let sched_repo = agency_repo.clone();
        let sched_sup = supervisor.clone();
        let sched_db = db.clone();
        let sched_secrets = secrets.clone();
        let sched_bus = bus.clone();
        let sched_local_ai = local_ai_enabled.clone();
        let sched_backups = paths.backups_dir.clone();
        let sched_interval = discovery_interval_secs.clone();
        let sched_cancel = supervisor.cancel_token();
        let sched_run_backup = allow_ollama_autostart; // production only
        tokio::spawn(async move {
            let mut last_inbox_bucket: u64 = 0;
            let mut last_pg_sync_bucket: u64 = 0;
            let enrichment_running = Arc::new(AtomicBool::new(false));
            let triage_running = Arc::new(AtomicBool::new(false));
            let pg_sync_running = Arc::new(AtomicBool::new(false));
            let web_sync_running = Arc::new(AtomicBool::new(false));
            loop {
                let wait_secs = sched_interval.load(Ordering::SeqCst).max(30);
                // 1) Daily automatic local SQLite backup while app is open (production only)
                if sched_run_backup {
                    let today = chrono::Utc::now().format("%Y-%m-%d").to_string();
                    let daily_file = sched_backups.join(format!("daily-{today}.sqlite"));
                    if !daily_file.exists() {
                        if let Err(e) = sched_db.backup_to(&daily_file).await {
                            tracing::warn!("daily auto-backup skipped: {e}");
                        } else {
                            tracing::info!("created daily local SQLite backup at {}", daily_file.display());
                        }
                    }
                }
                if !sched_sup.is_global_paused() {
                    // 2) Auto-sweep any unverified contacts (old or new) for bounce check + legal check
                    let ct_repo = ContactRepo::new(sched_db.clone());
                    if let Ok(unverified) = ct_repo.list_unverified_with_email(20).await {
                        for ct in unverified {
                            if let Some(ref em) = ct.email {
                                let idem = format!("verify:{}:{}", ct.id, em.to_ascii_lowercase());
                                let _ = sched_sup
                                    .enqueue(
                                        job_types::JOB_VERIFICATION,
                                        serde_json::json!({ "contact_id": ct.id, "email": em }),
                                        4,
                                        3,
                                        Some(&idem),
                                    )
                                    .await;
                            }
                        }
                    }
                    // 3) Evaluate legal eligibility for any verified contacts missing an eligibility record
                    let compliance_bg = ComplianceService::new(sched_db.clone());
                    if let Ok(missing_elig) = ct_repo.list_verified_without_eligibility(30).await {
                        for ct in missing_elig {
                            let _ = compliance_bg.evaluate_eligibility(&ct, None).await;
                        }
                    }
                    // 4) Automated multi-step sequence runner (creates approval-locked follow-up drafts safely)
                    if !sched_sup.is_sending_paused() {
                        let em_repo = EmailRepo::new(sched_db.clone());
                        let now_s = now_iso();
                        if let Ok(due) = em_repo.list_due_enrollments(&now_s, 15).await {
                            let accounts = em_repo.list_accounts().await.unwrap_or_default();
                            let default_acct = accounts.iter().find(|a| a.status == "ready" || a.status == "configured");
                            for enr in due {
                                let steps = em_repo.list_sequence_steps(&enr.sequence_id).await.unwrap_or_default();
                                let next_idx = enr.current_step + 1;
                                let Some(step) = steps.iter().find(|s| s.step_order == next_idx).cloned() else {
                                    let _ = em_repo.advance_enrollment(&enr.id, enr.current_step, "completed", None).await;
                                    continue;
                                };
                                let Ok(contact) = ct_repo.get(&enr.contact_id).await else {
                                    let _ = em_repo.advance_enrollment(&enr.id, enr.current_step, "stopped_missing_contact", None).await;
                                    continue;
                                };
                                let check = compliance_bg.evaluate_eligibility(&contact, None).await;
                                if check.as_ref().map(|c| c.result == "blocked").unwrap_or(true) {
                                    let _ = em_repo.advance_enrollment(&enr.id, enr.current_step, "stopped_compliance", None).await;
                                    continue;
                                }
                                if let Some(acct) = default_acct {
                                    let cfg_v: serde_json::Value = step
                                        .configuration_json
                                        .as_deref()
                                        .and_then(|s| serde_json::from_str(s).ok())
                                        .unwrap_or_default();
                                    let subj = cfg_v["subject"]
                                        .as_str()
                                        .unwrap_or("Quick follow-up")
                                        .to_string();
                                    let body = cfg_v["body"]
                                        .as_str()
                                        .unwrap_or("Just following up on my previous note — let me know if this is worth a quick chat. Reply stop anytime.")
                                        .to_string();
                                    let email_svc = EmailService::new(sched_db.clone());
                                    let _ = email_svc
                                        .create_draft(None, contact.id.clone(), acct.id.clone(), subj, body.clone(), Some(format!("<p>{body}</p>")))
                                        .await;
                                }
                                let next_at = (chrono::Utc::now() + chrono::Duration::seconds(step.delay_seconds.max(86_400))).to_rfc3339();
                                let _ = em_repo.advance_enrollment(&enr.id, next_idx, "active", Some(&next_at)).await;
                                sched_bus.emit(
                                    events::JOB_PROGRESS,
                                    serde_json::json!({ "stage": "sequence_draft_created", "enrollment_id": enr.id, "step": next_idx }),
                                );
                            }
                        }
                    }
                    // 5) Periodic Background AI Enrichment Agent (non-blocking spawned task so discovery never stalls!)
                    if enrichment_running
                        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                        .is_ok()
                    {
                        let e_db = sched_db.clone();
                        let e_secrets = sched_secrets.clone();
                        let e_sup = sched_sup.clone();
                        let e_bus = sched_bus.clone();
                        let e_flag = enrichment_running.clone();
                        tokio::spawn(async move {
                            let _ = tokio::time::timeout(
                                Duration::from_secs(120),
                                enrichment_agent::run_enrichment_agent_cycle(&e_db, &e_secrets, &e_sup, &e_bus),
                            )
                            .await;
                            e_flag.store(false, Ordering::SeqCst);
                        });
                    }
                    // 5b) Periodic Background AI Decision Agents (Opportunity Approval + REVIEW Contact Triage)
                    if triage_running
                        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                        .is_ok()
                    {
                        let t_db = sched_db.clone();
                        let t_secrets = sched_secrets.clone();
                        let t_bus = sched_bus.clone();
                        let t_flag = triage_running.clone();
                        tokio::spawn(async move {
                            let _ = tokio::time::timeout(
                                Duration::from_secs(120),
                                ai_triage_agents::run_ai_triage_cycle(&t_db, &t_secrets, &t_bus),
                            )
                            .await;
                            t_flag.store(false, Ordering::SeqCst);
                        });
                    }
                    // 8) Periodic Cogwright website booking & SendPulse webhook event sync (non-blocking, every cycle)
                    if web_sync_running
                        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                        .is_ok()
                    {
                        let w_db = sched_db.clone();
                        let w_secrets = sched_secrets.clone();
                        let w_flag = web_sync_running.clone();
                        let w_local_ai = sched_local_ai.load(Ordering::SeqCst);
                        tokio::spawn(async move {
                            let _ = tokio::time::timeout(
                                Duration::from_secs(30),
                                website_sync::run_website_meeting_sync(&w_db, &w_secrets),
                            )
                            .await;
                            let _ = tokio::time::timeout(
                                Duration::from_secs(30),
                                website_sync::run_sendpulse_events_sync(&w_db, &w_secrets),
                            )
                            .await;
                            let _ = tokio::time::timeout(
                                Duration::from_secs(30),
                                website_sync::run_inbound_replies_sync(&w_db, &w_secrets),
                            )
                            .await;
                            let _ = tokio::time::timeout(
                                Duration::from_secs(60),
                                outreach_autopilot::run_autopilot_cycle(&w_db, &w_secrets, w_local_ai, false),
                            )
                            .await;
                            w_flag.store(false, Ordering::SeqCst);
                        });
                    }
                    // 7) Periodic Cloud Postgres mirror sync every 15 minutes (non-blocking, batched, 180s timeout!)
                    let pg_bucket = chrono::Utc::now().timestamp().max(0) as u64 / 900;
                    if pg_bucket > last_pg_sync_bucket
                        && pg_sync_running
                            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                            .is_ok()
                    {
                        last_pg_sync_bucket = pg_bucket;
                        let p_db = sched_db.clone();
                        let p_secrets = sched_secrets.clone();
                        let p_flag = pg_sync_running.clone();
                        tokio::spawn(async move {
                            let _ = tokio::time::timeout(
                                Duration::from_secs(180),
                                postgres_sync::maybe_run_periodic_postgres_sync(&p_db, &p_secrets),
                            )
                            .await;
                            p_flag.store(false, Ordering::SeqCst);
                        });
                    }
                    // 6) Periodic background IMAP inbox sync every 5 minutes (so replies auto-stop sequences!)
                    let inbox_bucket = chrono::Utc::now().timestamp().max(0) as u64 / 300;
                    if inbox_bucket > last_inbox_bucket {
                        last_inbox_bucket = inbox_bucket;
                        let em_repo = EmailRepo::new(sched_db.clone());
                        if let Ok(accounts) = em_repo.list_accounts().await {
                            for acct in accounts.into_iter().filter(|a| a.imap_host.is_some()) {
                                if let (Some(host), Some(kc_ref)) = (acct.imap_host.clone(), acct.keychain_reference.clone()) {
                                    let port = acct.imap_port.unwrap_or(993) as u16;
                                    let cfg = ImapConfig {
                                        host,
                                        port,
                                        username: acct.email_address.clone(),
                                        keychain_reference: kc_ref,
                                    };
                                    if let Ok(client) = ImapSyncClient::from_secret_store(cfg, sched_secrets.as_ref()) {
                                        if let Ok(msgs) = client.fetch_unseen(10).await {
                                            let inbox_svc = InboxService::new(sched_db.clone());
                                            for msg in msgs {
                                                let thread_id = format!("imap-{}", msg.uid);
                                                let th = EmailThread {
                                                    id: thread_id.clone(),
                                                    contact_id: em_repo.find_contact_id_by_email(&msg.from).await.ok().flatten(),
                                                    provider_thread_id: Some(msg.message_id.clone()),
                                                    subject: Some(msg.subject.clone()),
                                                    last_message_at: Some(msg.received_at.clone()),
                                                    status: "open".into(),
                                                };
                                                let inbound = InboundMessage {
                                                    id: new_id(),
                                                    thread_id,
                                                    provider_message_id: msg.message_id,
                                                    sender: Some(msg.from),
                                                    recipient: Some(acct.email_address.clone()),
                                                    subject: Some(msg.subject),
                                                    body_text: Some(msg.body_text),
                                                    body_html: None,
                                                    received_at: msg.received_at,
                                                    classification: None,
                                                    classification_confidence: None,
                                                    requires_review: true,
                                                };
                                                if let Ok((cat, _)) = inbox_svc.ingest_reply(&th, inbound).await {
                                                    sched_bus.emit(
                                                        events::EMAIL_REPLY_RECEIVED,
                                                        serde_json::json!({ "category": cat.as_str(), "account": acct.email_address }),
                                                    );
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                if !sched_sup.is_global_paused() && !sched_sup.is_discovery_paused() {
                    if let Ok(sources) = sched_repo.list_discovery_sources().await {
                        let bucket = chrono::Utc::now().timestamp().max(0) as u64 / wait_secs;
                        for src in sources.into_iter().filter(|s| s.enabled) {
                            let idem = format!("discovery:{}:{bucket}", src.id);
                            let _ = sched_sup
                                .enqueue(
                                    job_types::JOB_DISCOVERY,
                                    serde_json::json!({ "source_id": src.id }),
                                    4,
                                    3,
                                    Some(&idem),
                                )
                                .await;
                        }
                    }
                }
                tokio::select! {
                    _ = sched_cancel.cancelled() => {
                        tracing::info!("continuous discovery scheduler stopped");
                        break;
                    }
                    _ = tokio::time::sleep(Duration::from_secs(wait_secs.min(60))) => {}
                }
            }
        });

        // Auto-start Ollama while the app is open (if installed & enabled & memory permits).
        // Stopped automatically on app quit so no background daemon lingers!
        if allow_ollama_autostart && saved_local_ai {
            let child_slot = ollama_child.clone();
            let bus_ollama = bus.clone();
            tokio::spawn(async move {
                if probe_ollama_models().await.is_some() {
                    tracing::info!("ollama already running externally on 127.0.0.1:11434");
                    return;
                }
                if sample_macos_memory().should_throttle_local_ai() {
                    tracing::warn!("skipping ollama auto-start due to high macOS memory pressure");
                    return;
                }
                if let Some(bin) = find_ollama_binary() {
                    match std::process::Command::new(&bin)
                        .arg("serve")
                        .stdin(std::process::Stdio::null())
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null())
                        .spawn()
                    {
                        Ok(child) => {
                            let mut guard = child_slot.lock().await;
                            *guard = Some(child);
                            drop(guard);
                            tracing::info!("started managed ollama serve from {}", bin.display());
                            bus_ollama.emit(
                                events::SYSTEM_HEALTH_CHANGED,
                                serde_json::json!({ "ollama": "started_managed" }),
                            );
                        }
                        Err(e) => tracing::warn!("failed starting ollama serve: {e}"),
                    }
                }
            });
        }

        Ok(Self {
            company_repo: CompanyRepo::new(db.clone()),
            contact_repo: ContactRepo::new(db.clone()),
            email_repo: EmailRepo::new(db.clone()),
            research_repo: ResearchRepo::new(db.clone()),
            crm_repo: CrmRepo::new(db.clone()),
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
            local_ai_enabled,
            discovery_interval_secs,
            discovery_cursor,
            discovery_regions,
            ollama_child,
            started_at: Instant::now(),
        })
    }

    pub async fn shutdown(&self) {
        let _ = self.supervisor.shutdown().await;
        self.stop_managed_ollama().await;
        self.db.checkpoint_and_close().await;
    }

    pub async fn get_ollama_status(&self) -> OllamaStatus {
        let binary = find_ollama_binary();
        let models = probe_ollama_models().await;
        let running = models.is_some();
        let managed = self.ollama_child.lock().await.is_some();
        OllamaStatus {
            installed: binary.is_some(),
            binary_path: binary.map(|p| p.display().to_string()),
            running,
            managed_by_app: managed,
            models: models.unwrap_or_default(),
            auto_start_enabled: self.local_ai_enabled.load(Ordering::SeqCst),
        }
    }

    pub async fn start_ollama_now(&self) -> DomainResult<OllamaStatus> {
        if probe_ollama_models().await.is_some() {
            return Ok(self.get_ollama_status().await);
        }
        let bin = find_ollama_binary()
            .ok_or_else(|| DomainError::NotFound { entity: "ollama".into(), id: "binary".into() })?;
        let child = std::process::Command::new(&bin)
            .arg("serve")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|e| DomainError::Provider(format!("failed to start ollama serve: {e}")))?;
        {
            let mut guard = self.ollama_child.lock().await;
            *guard = Some(child);
        }
        // Wait briefly for Ollama API to become ready
        for _ in 0..8 {
            if probe_ollama_models().await.is_some() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(350)).await;
        }
        Ok(self.get_ollama_status().await)
    }

    pub async fn stop_managed_ollama(&self) {
        let mut guard = self.ollama_child.lock().await;
        if let Some(mut child) = guard.take() {
            let _ = child.kill();
            let _ = child.wait();
            // Also terminate any orphaned llama-server child spawned by our managed ollama serve
            let _ = std::process::Command::new("pkill")
                .args(["-f", "libexec/lib/ollama/llama-server"])
                .status();
            tracing::info!("stopped managed ollama serve and llama-server cleanly on exit");
        }
    }

    /// One-click save for search/discovery API keys (Serper, Brave, Google Places) directly from Settings.
    /// Stores the key strictly in macOS Keychain and creates/updates the matching discovery source.
    pub async fn save_discovery_api_key(
        &self,
        source_type: &str,
        name: &str,
        api_key: &str,
    ) -> DomainResult<DiscoverySource> {
        let existing = self
            .agency_repo
            .list_discovery_sources()
            .await?
            .into_iter()
            .find(|s| s.source_type == source_type);
        let id = existing.as_ref().map(|s| s.id.clone());
        let (default_daily, default_monthly) = match source_type {
            "google_places" => (25, 800),
            "google_custom_search" => (90, 2700),
            "brave_search" => (60, 1800),
            _ => (100, 3000),
        };
        let cfg = existing
            .as_ref()
            .and_then(|s| s.configuration_json.clone())
            .unwrap_or_else(|| {
                serde_json::json!({
                    "limit": 15,
                    "auto_research": true,
                    "min_quality_score": 40,
                    "daily_request_cap": default_daily,
                    "monthly_request_cap": default_monthly,
                })
                .to_string()
            });
        self.save_discovery_source(
            id,
            existing.map(|s| s.name).unwrap_or_else(|| name.to_string()),
            source_type.to_string(),
            cfg,
            Some(api_key.trim().to_string()),
            true,
        )
        .await
    }

    /// Saves Google Programmable Search (CSE) API key in Keychain + non-secret Search Engine ID (`cx`)
    /// with a hard `90/day · 2,700/mo` free-tier cap (safely under Google's 100/day free limit).
    pub async fn save_google_cse_config(
        &self,
        api_key: &str,
        search_engine_id: &str,
    ) -> DomainResult<DiscoverySource> {
        let cx = search_engine_id.trim();
        if cx.is_empty() {
            return Err(DomainError::Validation(
                "Google Search Engine ID (cx) is required".into(),
            ));
        }
        let existing = self
            .agency_repo
            .list_discovery_sources()
            .await?
            .into_iter()
            .find(|s| s.source_type == "google_custom_search");
        let id = existing.as_ref().map(|s| s.id.clone());
        let mut cfg_val: serde_json::Value = existing
            .as_ref()
            .and_then(|s| s.configuration_json.as_deref())
            .and_then(|raw| serde_json::from_str(raw).ok())
            .unwrap_or_else(|| {
                serde_json::json!({
                    "limit": 10,
                    "auto_research": true,
                    "min_quality_score": 40,
                    "daily_request_cap": 90,
                    "monthly_request_cap": 2700,
                })
            });
        cfg_val["search_engine_id"] = serde_json::json!(cx);
        let key_opt = Some(api_key.trim().to_string()).filter(|k| !k.is_empty());
        self.save_discovery_source(
            id,
            "Google Custom Search (Smart Syntax)".to_string(),
            "google_custom_search".to_string(),
            cfg_val.to_string(),
            key_opt,
            true,
        )
        .await
    }

    // --- Dashboard, Health & Backup ---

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
        let mem = sample_macos_memory();
        let local_ai_active =
            self.local_ai_enabled.load(Ordering::SeqCst) && !mem.should_throttle_local_ai();
        Ok(SystemHealth {
            database_ok: true,
            wal_mode: wal,
            app_data_dir: self.paths.root.display().to_string(),
            memory_budget_gb: self.config.memory_budget_gb,
            memory_used_mb: mem.used_mb,
            memory_total_mb: mem.total_mb,
            memory_pressure: mem.pressure,
            workers_running: self.supervisor.is_running(),
            global_paused: self.supervisor.is_global_paused(),
            sending_paused: self.supervisor.is_sending_paused(),
            local_ai_enabled: local_ai_active,
            playwright_available: PlaywrightSidecar::is_available(),
            uptime_seconds: self.started_at.elapsed().as_secs(),
        })
    }

    pub async fn backup_database_now(&self) -> DomainResult<String> {
        let stamp = chrono::Utc::now().format("%Y%m%dT%H%M%SZ");
        let dest = self.paths.backups_dir.join(format!("sales-os-{stamp}.sqlite"));
        self.db.backup_to(&dest).await?;
        let _ = self
            .db
            .log_audit(
                "database_backup_created",
                Some("database"),
                None,
                Some(serde_json::json!({ "path": dest.display().to_string() })),
            )
            .await;
        Ok(dest.display().to_string())
    }

    pub async fn list_services(&self) -> DomainResult<Vec<ServiceOffering>> {
        self.agency_repo.list_services().await
    }

    pub async fn update_service(
        &self,
        id: String,
        description: Option<String>,
        ideal_customer_profile: Option<String>,
        pricing_guidance: Option<String>,
        proof_points_json: Option<String>,
    ) -> DomainResult<()> {
        self.agency_repo
            .update_service(
                &id,
                description.as_deref(),
                ideal_customer_profile.as_deref(),
                pricing_guidance.as_deref(),
                proof_points_json.as_deref(),
            )
            .await
    }

    pub async fn get_agency_profile(&self) -> DomainResult<Option<AgencyProfile>> {
        self.agency_repo.get_agency_profile().await
    }

    pub async fn save_agency_profile(
        &self,
        name: String,
        website: Option<String>,
        description: Option<String>,
        positioning: Option<String>,
    ) -> DomainResult<AgencyProfile> {
        let existing = self.agency_repo.get_agency_profile().await?;
        let now = now_iso();
        let profile = AgencyProfile {
            id: existing.as_ref().map(|p| p.id.clone()).unwrap_or_else(|| "default-agency".into()),
            name,
            website,
            description,
            positioning,
            created_at: existing.map(|p| p.created_at).unwrap_or_else(|| now.clone()),
            updated_at: now,
        };
        self.agency_repo.upsert_agency_profile(&profile).await?;
        Ok(profile)
    }

    pub async fn import_companies_xlsx(&self, file_path: &str) -> DomainResult<(usize, usize)> {
        let path = std::path::Path::new(file_path);
        let records = parse_xlsx_companies(path)?;
        let (_companies, created, dedup) = self.discovery.ingest_batch(&records, None).await?;
        Ok((created, dedup))
    }

    pub async fn generate_email_draft(&self, contact_id: &str) -> DomainResult<ai_engine::GeneratedEmailDraft> {
        let contact = self.contact_repo.get(contact_id).await?;
        let company = self.company_repo.get(&contact.company_id).await?;
        let agency = self.agency_repo.get_agency_profile().await?;
        let services = self.agency_repo.list_services().await.unwrap_or_default();
        let agency_ctx = match agency {
            Some(a) => format!(
                "{} — {} ({})",
                a.name,
                a.description.unwrap_or_default(),
                a.positioning.unwrap_or_default()
            ),
            None => {
                let svc_names: Vec<String> = services.iter().take(4).map(|s| s.name.clone()).collect();
                format!("Software & AI Services Agency offering: {}", svc_names.join(", "))
            }
        };
        let enrich = build_enrichment_config(
            &self.db,
            &self.secrets,
            self.local_ai_enabled.load(Ordering::SeqCst),
        )
        .await;
        let cloud_ref = enrich
            .cloud_llm
            .as_ref()
            .map(|(n, u, k, m)| (n.as_str(), u.as_str(), k.as_str(), m.as_str()));
        let draft = ai_engine::generate_outreach_draft(
            cloud_ref,
            enrich.allow_local_ollama,
            &agency_ctx,
            contact.full_name.as_deref().unwrap_or("there"),
            &company.name,
            company.pain_point.as_deref().unwrap_or("Potential opportunity to automate repetitive workflows."),
            company.pitch_summary.as_deref().unwrap_or("Offer a short discovery audit to explore practical quick wins."),
            company.buyer_reason.as_deref().unwrap_or("Active B2B company website"),
        )
        .await;
        Ok(draft)
    }

    pub async fn generate_reply_draft(
        &self,
        inbound_subject: &str,
        inbound_body: &str,
        classification: &str,
    ) -> DomainResult<ai_engine::GeneratedEmailDraft> {
        let agency = self.agency_repo.get_agency_profile().await?;
        let agency_ctx = agency
            .map(|a| format!("{} — {}", a.name, a.description.unwrap_or_default()))
            .unwrap_or_else(|| "Software & AI Automation Services Agency".into());
        let enrich = build_enrichment_config(
            &self.db,
            &self.secrets,
            self.local_ai_enabled.load(Ordering::SeqCst),
        )
        .await;
        let cloud_ref = enrich
            .cloud_llm
            .as_ref()
            .map(|(n, u, k, m)| (n.as_str(), u.as_str(), k.as_str(), m.as_str()));
        Ok(ai_engine::generate_reply_draft(
            cloud_ref,
            enrich.allow_local_ollama,
            &agency_ctx,
            inbound_subject,
            inbound_body,
            classification,
        )
        .await)
    }

    pub async fn send_test_email(
        &self,
        account_id: &str,
        to_email: &str,
        subject: &str,
        text_body: &str,
        html_body: Option<String>,
    ) -> DomainResult<SendResult> {
        use domain::{EmailProvider, OutboundEmailPayload};
        let acct = self.email_repo.get_account(account_id).await?;
        let kc_ref = acct
            .keychain_reference
            .ok_or_else(|| DomainError::Security("email account missing Keychain reference".into()))?;
        let req = OutboundEmailPayload {
            from_email: acct.email_address.clone(),
            to_email: to_email.trim().to_string(),
            reply_to: None,
            subject: format!("[TEST] {subject}"),
            text_body: text_body.to_string(),
            html_body,
            message_id_header: None,
        };
        if acct.provider_type == "gmail_oauth" {
            let provider = GmailApiProvider::from_secret_store(&kc_ref, self.secrets.as_ref())?;
            provider.send(req).await
        } else if acct.provider_type == "sendpulse_api" {
            let provider = SendPulseEmailProvider::from_secret_store(
                &kc_ref,
                None,
                self.secrets.as_ref(),
            )?;
            provider.send(req).await
        } else {
            let host = acct
                .smtp_host
                .ok_or_else(|| DomainError::Validation("account missing smtp_host".into()))?;
            let port = acct.smtp_port.unwrap_or(587) as u16;
            let cfg = SmtpConfig::from_account(host, port, acct.email_address, kc_ref);
            let provider = SmtpEmailProvider::from_secret_store(cfg, self.secrets.as_ref())?;
            provider.send(req).await
        }
    }

    pub async fn sync_inbound_replies_now(&self) -> DomainResult<u64> {
        website_sync::run_inbound_replies_sync(&self.db, &self.secrets).await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn send_thread_reply(
        &self,
        thread_id: &str,
        account_id: &str,
        to_email: &str,
        subject: &str,
        text_body: &str,
        html_body: Option<String>,
    ) -> DomainResult<SendResult> {
        use domain::{compute_draft_hash, EmailProvider, OutboundEmailPayload};
        let to = to_email.trim().to_string();
        if !to.contains('@') {
            return Err(DomainError::Validation("Valid recipient email is required".into()));
        }
        let clean_text = text_body.trim().to_string();
        let clean_html = html_body
            .map(|h| h.trim().to_string())
            .filter(|h| !h.is_empty());
        if clean_text.is_empty() && clean_html.is_none() {
            return Err(DomainError::Validation("Reply body cannot be empty".into()));
        }
        let acct = self.email_repo.get_account(account_id).await?;
        let kc_ref = acct
            .keychain_reference
            .clone()
            .ok_or_else(|| DomainError::Security("email account missing Keychain reference".into()))?;
        let final_html = clean_html.clone().unwrap_or_else(|| {
            clean_text
                .split("\n\n")
                .map(|p| format!("<p>{}</p>", p.replace('\n', "<br/>")))
                .collect::<Vec<_>>()
                .join("")
        });
        let req = OutboundEmailPayload {
            from_email: acct.email_address.clone(),
            to_email: to.clone(),
            reply_to: Some(acct.email_address.clone()),
            subject: subject.trim().to_string(),
            text_body: if clean_text.is_empty() {
                final_html.clone()
            } else {
                clean_text.clone()
            },
            html_body: Some(final_html.clone()),
            message_id_header: None,
        };
        let res = if acct.provider_type == "gmail_oauth" {
            let provider = GmailApiProvider::from_secret_store(&kc_ref, self.secrets.as_ref())?;
            provider.send(req).await?
        } else if acct.provider_type == "sendpulse_api" {
            let from_name = self
                .agency_repo
                .get_agency_profile()
                .await
                .ok()
                .flatten()
                .map(|a| a.name);
            let provider =
                SendPulseEmailProvider::from_secret_store(&kc_ref, from_name, self.secrets.as_ref())?;
            provider.send(req).await?
        } else {
            let host = acct
                .smtp_host
                .ok_or_else(|| DomainError::Validation("account missing smtp_host".into()))?;
            let port = acct.smtp_port.unwrap_or(587) as u16;
            let cfg = SmtpConfig::from_account(host, port, acct.email_address.clone(), kc_ref);
            let provider = SmtpEmailProvider::from_secret_store(cfg, self.secrets.as_ref())?;
            provider.send(req).await?
        };

        let now = now_iso();
        let contact_id = self
            .email_repo
            .find_contact_id_by_email(&to)
            .await
            .ok()
            .flatten();
        if let Some(cid) = contact_id {
            let out_msg = OutboundMessage {
                id: new_id(),
                campaign_id: None,
                contact_id: cid,
                account_id: acct.id.clone(),
                subject: Some(subject.trim().to_string()),
                html_body: Some(final_html.clone()),
                text_body: Some(clean_text.clone()),
                status: "sent".into(),
                approved_version_hash: Some(compute_draft_hash(subject.trim(), &clean_text, &final_html)),
                approved_at: Some(now.clone()),
                scheduled_at: Some(now.clone()),
                sent_at: Some(now.clone()),
                provider_message_id: res.provider_message_id.clone(),
                created_at: now.clone(),
            };
            let _ = self.email_repo.create_outbound_draft(&out_msg).await;
        }
        let _ = sqlx::query(
            "UPDATE email_threads SET status = 'replied', last_message_at = ? WHERE id = ?",
        )
        .bind(&now)
        .bind(thread_id)
        .execute(self.db.pool())
        .await;
        let _ = self
            .db
            .log_audit(
                "thread_reply_sent",
                Some("email_thread"),
                Some(thread_id),
                Some(serde_json::json!({
                    "to": to,
                    "from": acct.email_address,
                    "provider_message_id": res.provider_message_id,
                })),
            )
            .await;
        Ok(res)
    }

    pub async fn delete_sequence_step(&self, step_id: &str) -> DomainResult<()> {
        self.email_repo.delete_sequence_step(step_id).await
    }

    // --- Discovery, Companies, Research, Opportunities ---

    pub async fn import_companies_csv(&self, csv_content: &str) -> DomainResult<(usize, usize)> {
        let started = now_iso();
        let res = self.discovery.import_csv(csv_content).await?;
        // Auto-queue research for newly imported companies using the exact JOB_RESEARCH constant
        if res.0 > 0 {
            if let Ok(recent) = self.company_repo.list(res.0.min(100) as i64, 0).await {
                for co in recent {
                    if co.source_status == "discovered" && co.website.is_some() {
                        let idem = format!("research:{}:csv", co.id);
                        let _ = self
                            .supervisor
                            .enqueue(
                                job_types::JOB_RESEARCH,
                                serde_json::json!({ "company_id": co.id }),
                                3,
                                5,
                                Some(&idem),
                            )
                            .await;
                    }
                }
            }
        }
        let run = DiscoveryRun {
            id: new_id(),
            source_id: None,
            status: "completed".into(),
            started_at: Some(started),
            completed_at: Some(now_iso()),
            records_found: (res.0 + res.1) as i64,
            records_imported: res.0 as i64,
            error_message: None,
        };
        let _ = self.agency_repo.save_discovery_run(&run).await;
        let _ = self
            .db
            .log_audit(
                "companies_csv_imported",
                Some("discovery"),
                Some(&run.id),
                Some(serde_json::json!({ "created": res.0, "deduplicated": res.1 })),
            )
            .await;
        self.bus.emit(
            events::DISCOVERY_COMPANY_FOUND,
            serde_json::json!({ "created": res.0, "deduplicated": res.1 }),
        );
        Ok(res)
    }

    pub async fn list_discovery_runs(&self, limit: i64) -> DomainResult<Vec<DiscoveryRun>> {
        self.agency_repo.list_discovery_runs(limit).await
    }

    pub async fn list_discovery_sources(&self) -> DomainResult<Vec<DiscoverySource>> {
        self.agency_repo.list_discovery_sources().await
    }

    pub async fn save_discovery_source(
        &self,
        id: Option<String>,
        name: String,
        source_type: String,
        configuration_json: String,
        api_key: Option<String>,
        enabled: bool,
    ) -> DomainResult<DiscoverySource> {
        let source_id = id.unwrap_or_else(new_id);
        let mut cfg: serde_json::Value =
            serde_json::from_str(&configuration_json).unwrap_or_else(|_| serde_json::json!({}));
        if let Some(key) = api_key.filter(|k| !k.trim().is_empty()) {
            let kc_ref = format!("discovery/{source_id}");
            self.secrets.set_secret(&kc_ref, &key)?;
            cfg["keychain_reference"] = serde_json::json!(kc_ref);
        }
        let src = DiscoverySource {
            id: source_id,
            name,
            source_type,
            configuration_json: Some(cfg.to_string()),
            enabled,
            last_run_at: None,
            created_at: now_iso(),
        };
        self.agency_repo.upsert_discovery_source(&src).await?;
        Ok(src)
    }

    pub async fn toggle_discovery_source(&self, id: &str, enabled: bool) -> DomainResult<()> {
        self.agency_repo
            .set_discovery_source_enabled(id, enabled)
            .await
    }

    pub async fn delete_discovery_source(&self, id: &str) -> DomainResult<()> {
        self.agency_repo.delete_discovery_source(id).await
    }

    pub async fn run_discovery_now(&self) -> DomainResult<usize> {
        let sources = self.agency_repo.list_discovery_sources().await?;
        let mut queued = 0usize;
        let ts = chrono::Utc::now().timestamp_millis();
        for src in sources.into_iter().filter(|s| s.enabled) {
            let idem = format!("discovery-manual:{}:{ts}", src.id);
            let (_, created) = self
                .supervisor
                .enqueue(
                    job_types::JOB_DISCOVERY,
                    serde_json::json!({ "source_id": src.id }),
                    3,
                    3,
                    Some(&idem),
                )
                .await?;
            if created {
                queued += 1;
            }
        }
        Ok(queued)
    }

    pub fn get_discovery_interval_secs(&self) -> u64 {
        self.discovery_interval_secs.load(Ordering::SeqCst)
    }

    pub async fn set_discovery_interval_secs(&self, seconds: u64) -> DomainResult<u64> {
        let clamped = seconds.clamp(120, 86400);
        self.discovery_interval_secs
            .store(clamped, Ordering::SeqCst);
        self.agency_repo
            .set_setting("discovery_interval_secs", serde_json::json!(clamped))
            .await?;
        Ok(clamped)
    }

    pub fn get_discovery_market_status(&self) -> (MarketLocation, String, Vec<String>, u64) {
        let cur = self.discovery_cursor.load(Ordering::SeqCst);
        let regions = self
            .discovery_regions
            .read()
            .map(|g| g.clone())
            .unwrap_or_else(|_| vec!["all".into()]);
        let (market, industry) = next_market_and_industry(cur, &regions);
        (market, industry, regions, cur)
    }

    pub async fn set_discovery_regions(&self, regions: Vec<String>) -> DomainResult<Vec<String>> {
        let clean: Vec<String> = if regions.is_empty() {
            vec!["all".into()]
        } else {
            regions
        };
        if let Ok(mut guard) = self.discovery_regions.write() {
            *guard = clean.clone();
        }
        self.agency_repo
            .set_setting("discovery_regions", serde_json::json!(clean))
            .await?;
        Ok(clean)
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

    pub async fn list_research_evidence(&self, report_id: &str) -> DomainResult<Vec<ResearchEvidence>> {
        self.research_repo.list_evidence_for_report(report_id).await
    }

    pub async fn list_opportunities(&self, limit: i64) -> DomainResult<Vec<Opportunity>> {
        self.opportunities.list(limit).await
    }

    pub async fn approve_opportunity(&self, id: &str) -> DomainResult<()> {
        self.opportunities.approve(id).await
    }

    // --- Contacts & Compliance ---

    pub async fn add_contact(
        &self,
        company_id: String,
        full_name: String,
        job_title: Option<String>,
        email: Option<String>,
        country: Option<String>,
    ) -> DomainResult<Contact> {
        let parts: Vec<&str> = full_name.split_whitespace().collect();
        let first_name = parts.first().map(|s| (*s).to_string());
        let last_name = if parts.len() > 1 {
            Some(parts[1..].join(" "))
        } else {
            None
        };
        let now = now_iso();
        let contact = Contact {
            id: new_id(),
            company_id,
            first_name,
            last_name,
            full_name: Some(full_name),
            job_title,
            seniority: None,
            email,
            email_status: Some("unverified".into()),
            phone: None,
            linkedin_url: None,
            country,
            created_at: now.clone(),
            updated_at: now,
        };
        let contact = self.contacts.add_contact(contact).await?;
        if let Some(ref em) = contact.email {
            if !em.trim().is_empty() {
                let idem = format!("verify:{}:{}", contact.id, em.to_ascii_lowercase());
                let _ = self
                    .supervisor
                    .enqueue(
                        job_types::JOB_VERIFICATION,
                        serde_json::json!({ "contact_id": contact.id, "email": em }),
                        4,
                        3,
                        Some(&idem),
                    )
                    .await;
            }
        }
        Ok(contact)
    }

    pub async fn discover_contacts_from_website(&self, company_id: &str) -> DomainResult<Vec<Contact>> {
        let company = self.company_repo.get(company_id).await?;
        let url = company
            .website
            .as_deref()
            .ok_or_else(|| DomainError::Validation("company has no website URL".into()))?;
        let crawler = WebCrawler::default_mac()?;
        let page = crawler.fetch_page(url).await?;
        let mut created = Vec::new();
        let mut used_emails = std::collections::HashSet::new();

        for (person_name, title) in page.decision_makers {
            if self
                .email_repo
                .find_contact_id_by_name(&company.id, &person_name)
                .await?
                .is_some()
            {
                continue;
            }
            let matched = crawler::match_email_to_person(&person_name, &page.emails_found)
                .filter(|em| used_emails.insert(em.clone()));
            if let Some(ref em) = matched {
                if self.email_repo.find_contact_id_by_email(em).await?.is_some() {
                    continue;
                }
            }
            let c = self
                .add_contact(
                    company.id.clone(),
                    person_name,
                    Some(title),
                    matched,
                    company.country.clone(),
                )
                .await?;
            created.push(c);
        }

        for email in page.emails_found {
            if used_emails.contains(&email)
                || self.email_repo.find_contact_id_by_email(&email).await?.is_some()
            {
                continue;
            }
            let is_role = crawler::is_role_based_email(&email);
            let c = self
                .add_contact(
                    company.id.clone(),
                    email.split('@').next().unwrap_or("Contact").to_string(),
                    Some(if is_role { "Generic / Role Inbox" } else { "Direct Contact" }.into()),
                    Some(email),
                    company.country.clone(),
                )
                .await?;
            created.push(c);
        }
        Ok(created)
    }

    pub async fn list_contacts(&self, company_id: Option<&str>, limit: i64) -> DomainResult<Vec<Contact>> {
        self.contacts.list_contacts(company_id, limit).await
    }

    pub async fn list_curated_leads(&self, limit: i64) -> DomainResult<Vec<CuratedLead>> {
        self.contact_repo.list_curated_leads(limit).await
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

    pub async fn get_sending_policy(&self) -> String {
        self.compliance.get_sending_policy().await
    }

    pub async fn set_sending_policy(&self, policy: &str) -> DomainResult<String> {
        self.compliance.set_sending_policy(policy).await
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

    // --- Email Accounts, Gmail OAuth & Domains ---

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

    pub fn open_external_url(&self, url: &str) -> DomainResult<()> {
        open_browser_url(url)
    }

    pub async fn connect_gmail_browser(
        &self,
        client_id: String,
        client_secret: Option<String>,
        login_hint: Option<String>,
    ) -> DomainResult<EmailAccount> {
        let shared = google_calendar::load_shared_google_oauth(&self.secrets)
            .await
            .map(|(c, _)| c);
        let eff_id = if client_id.trim().is_empty() {
            shared.as_ref().map(|c| c.client_id.clone()).unwrap_or_default()
        } else {
            client_id.trim().to_string()
        };
        if eff_id.is_empty() {
            return Err(DomainError::Validation(
                "Configure Google Cloud OAuth once in Settings → Google Cloud OAuth first.".into(),
            ));
        }
        let eff_secret = client_secret
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .or_else(|| shared.and_then(|c| c.client_secret));
        let _ = google_calendar::save_google_oauth_config(
            &self.secrets,
            eff_id.clone(),
            eff_secret.clone(),
        )
        .await;
        let (email_address, tokens) = run_gmail_browser_oauth(
            &eff_id,
            eff_secret.as_deref(),
            login_hint.as_deref(),
            180,
        )
        .await?;
        let id = new_id();
        let kc_ref = format!("gmail/{id}");
        let secret_payload = serde_json::json!({
            "access_token": tokens.access_token,
            "refresh_token": tokens.refresh_token,
            "client_id": eff_id,
        });
        self.secrets.set_secret(&kc_ref, &secret_payload.to_string())?;
        let acct = EmailAccount {
            id,
            email_address,
            provider_type: "gmail_oauth".into(),
            auth_type: "oauth2_pkce_browser".into(),
            keychain_reference: Some(kc_ref),
            smtp_host: None,
            smtp_port: None,
            imap_host: None,
            imap_port: None,
            status: "ready".into(),
            daily_limit: Some(50),
            last_successful_send: None,
            last_sync_at: None,
            created_at: now_iso(),
        };
        self.email.upsert_account(&acct).await?;
        let _ = self
            .db
            .log_audit(
                "gmail_oauth_connected",
                Some("email_account"),
                Some(&acct.id),
                Some(serde_json::json!({ "email": acct.email_address })),
            )
            .await;
        Ok(acct)
    }

    pub fn start_gmail_oauth(
        &self,
        client_id: &str,
        redirect_uri: &str,
        login_hint: Option<&str>,
    ) -> DomainResult<PkceChallenge> {
        generate_gmail_pkce(client_id, redirect_uri, login_hint)
    }

    pub async fn finish_gmail_oauth(
        &self,
        email_address: String,
        client_id: String,
        client_secret: Option<String>,
        code: String,
        verifier: String,
        redirect_uri: String,
    ) -> DomainResult<EmailAccount> {
        let tokens = exchange_auth_code(
            &client_id,
            client_secret.as_deref(),
            &code,
            &verifier,
            &redirect_uri,
        )
        .await?;
        let id = new_id();
        let kc_ref = format!("gmail/{id}");
        let secret_payload = serde_json::json!({
            "access_token": tokens.access_token,
            "refresh_token": tokens.refresh_token,
            "client_id": client_id,
        });
        self.secrets.set_secret(&kc_ref, &secret_payload.to_string())?;
        let acct = EmailAccount {
            id,
            email_address,
            provider_type: "gmail_oauth".into(),
            auth_type: "oauth2_pkce".into(),
            keychain_reference: Some(kc_ref),
            smtp_host: None,
            smtp_port: None,
            imap_host: None,
            imap_port: None,
            status: "ready".into(),
            daily_limit: Some(50),
            last_successful_send: None,
            last_sync_at: None,
            created_at: now_iso(),
        };
        self.email.upsert_account(&acct).await?;
        Ok(acct)
    }

    pub async fn connect_sendpulse_api(
        &self,
        email_address: String,
        api_key: String,
        from_name: Option<String>,
        daily_limit: Option<i64>,
    ) -> DomainResult<EmailAccount> {
        let sender = email_address.trim().to_string();
        if !sender.contains('@') {
            return Err(DomainError::Validation(
                "Valid verified sender email address is required".into(),
            ));
        }
        let provider = SendPulseEmailProvider::new(api_key.trim().to_string(), from_name, None)?;
        let _ = provider.verify_auth().await?;
        let kc_ref = "email/sendpulse-api-key".to_string();
        self.secrets.set_secret(&kc_ref, api_key.trim())?;
        let acct = EmailAccount {
            id: format!("sendpulse-{}", sender.replace(['@', '.'], "-")),
            email_address: sender,
            provider_type: "sendpulse_api".into(),
            auth_type: "api_key".into(),
            keychain_reference: Some(kc_ref),
            smtp_host: None,
            smtp_port: None,
            imap_host: None,
            imap_port: None,
            status: "ready".into(),
            daily_limit: daily_limit.or(Some(200)),
            last_successful_send: None,
            last_sync_at: None,
            created_at: now_iso(),
        };
        self.email.upsert_account(&acct).await?;
        Ok(acct)
    }

    pub async fn test_email_account(&self, account_id: &str) -> DomainResult<bool> {
        let acct = self.email_repo.get_account(account_id).await?;
        let kc_ref = acct
            .keychain_reference
            .ok_or_else(|| DomainError::Security("account has no Keychain credential".into()))?;
        if acct.provider_type == "gmail_oauth" {
            let ok = get_secret_nonblocking(&self.secrets, &kc_ref).await.is_some();
            self.email_repo
                .update_account_status(account_id, if ok { "ready" } else { "degraded" })
                .await?;
            return Ok(ok);
        }
        if acct.provider_type == "sendpulse_api" {
            let Some(key) = get_secret_nonblocking(&self.secrets, &kc_ref).await else {
                self.email_repo.update_account_status(account_id, "degraded").await?;
                return Ok(false);
            };
            let provider = SendPulseEmailProvider::new(key, None, None)?;
            match provider.verify_auth().await {
                Ok(_) => {
                    self.email_repo.update_account_status(account_id, "ready").await?;
                    return Ok(true);
                }
                Err(e) => {
                    self.email_repo.update_account_status(account_id, "degraded").await?;
                    return Err(e);
                }
            }
        }
        let host = acct
            .smtp_host
            .ok_or_else(|| DomainError::Validation("missing smtp_host".into()))?;
        let port = acct.smtp_port.unwrap_or(587) as u16;
        let cfg = SmtpConfig::from_account(host, port, acct.email_address, kc_ref);
        let provider = SmtpEmailProvider::from_secret_store(cfg, self.secrets.as_ref())?;
        match provider.test_connection().await {
            Ok(ok) => {
                self.email_repo
                    .update_account_status(account_id, "ready")
                    .await?;
                Ok(ok)
            }
            Err(err) => {
                self.email_repo
                    .update_account_status(account_id, "degraded")
                    .await?;
                Err(err)
            }
        }
    }

    pub async fn disconnect_account(&self, account_id: &str) -> DomainResult<()> {
        if let Ok(acct) = self.email_repo.get_account(account_id).await {
            if let Some(ref kc_ref) = acct.keychain_reference {
                let _ = self.secrets.delete_secret(kc_ref);
            }
        }
        self.email_repo.delete_account(account_id).await
    }

    pub async fn add_domain(&self, domain_name: &str) -> DomainResult<DomainRecord> {
        self.domain_health.add_domain(domain_name).await
    }

    pub async fn list_domains(&self) -> DomainResult<Vec<DomainRecord>> {
        self.domain_health.list_domains().await
    }

    pub async fn check_domain_dns(
        &self,
        domain_id: &str,
        domain_name: &str,
        selector: &str,
    ) -> DomainResult<Vec<DnsCheck>> {
        self.domain_health
            .check_domain_dns(domain_id, domain_name, selector)
            .await
    }

    pub async fn get_domain_health(&self, domain_id: &str) -> DomainResult<Vec<DnsCheck>> {
        self.domain_health.get_health(domain_id).await
    }

    // --- Campaigns, Templates, Drafts, Composer & Sequences ---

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

    pub async fn create_template(
        &self,
        name: String,
        subject: String,
        text_body: String,
        html_body: Option<String>,
    ) -> DomainResult<EmailTemplate> {
        let tpl = EmailTemplate {
            id: new_id(),
            name,
            subject: Some(subject),
            html_body: html_body.as_deref().map(security::sanitize_email_html),
            text_body: Some(text_body),
            version: 1,
            created_at: now_iso(),
        };
        self.email_repo.create_template(&tpl).await
    }

    pub async fn list_templates(&self) -> DomainResult<Vec<EmailTemplate>> {
        self.email_repo.list_templates().await
    }

    pub async fn create_email_draft(
        &self,
        campaign_id: Option<String>,
        contact_id: String,
        account_id: String,
        subject: String,
        text_body: String,
        html_body: Option<String>,
    ) -> DomainResult<OutboundMessage> {
        self.email
            .create_draft(campaign_id, contact_id, account_id, subject, text_body, html_body)
            .await
    }

    pub async fn update_email_draft(
        &self,
        id: &str,
        subject: String,
        text_body: String,
        html_body: Option<String>,
    ) -> DomainResult<OutboundMessage> {
        self.email
            .update_draft(id, &subject, &text_body, html_body.as_deref())
            .await
    }

    pub async fn list_outbound_messages(&self, limit: i64) -> DomainResult<Vec<OutboundMessage>> {
        self.email_repo.list_outbound_messages(limit).await
    }

    pub async fn approve_email_draft(&self, id: &str) -> DomainResult<OutboundMessage> {
        let msg = self.email.approve_draft(id).await?;
        self.bus.emit(
            events::EMAIL_APPROVED,
            serde_json::json!({ "message_id": id, "hash": msg.approved_version_hash }),
        );
        Ok(msg)
    }

    pub async fn queue_approved_message(&self, message_id: &str) -> DomainResult<String> {
        if self.supervisor.is_global_paused() || self.supervisor.is_sending_paused() {
            return Err(DomainError::Paused("sending is currently paused".into()));
        }
        let msg = self.email_repo.get_outbound(message_id).await?;
        if msg.approved_version_hash.is_none() {
            return Err(DomainError::ApprovalRequired("approve draft before queueing".into()));
        }
        let (job, _) = self
            .supervisor
            .enqueue(
                job_types::JOB_EMAIL_SEND,
                serde_json::json!({ "message_id": message_id }),
                1,
                1, // Never auto-retry sends blindly; handle reconciliation explicitly.
                Some(&format!("send:{message_id}")),
            )
            .await?;
        Ok(job.id)
    }

    pub async fn reconcile_send(
        &self,
        message_id: &str,
        confirmed_sent: bool,
        provider_message_id: Option<String>,
    ) -> DomainResult<()> {
        self.email
            .reconcile_message(message_id, confirmed_sent, provider_message_id.as_deref())
            .await
    }

    pub fn check_draft_content(
        &self,
        subject: &str,
        text_body: &str,
        html_body: Option<&str>,
    ) -> ContentCheckResult {
        check_email_content(subject, text_body, html_body)
    }

    pub fn preview_merge_fields(&self, template: &str, vars: &HashMap<String, String>) -> String {
        render_merge_fields(template, vars)
    }

    pub fn generate_video_card_html(
        &self,
        title: &str,
        video_url: &str,
        thumbnail_url: &str,
    ) -> String {
        build_video_thumbnail_html(title, video_url, thumbnail_url)
    }

    pub async fn send_with_provider(
        &self,
        message_id: &str,
        provider: &dyn domain::EmailProvider,
    ) -> DomainResult<SendResult> {
        let paused = self.supervisor.is_global_paused() || self.supervisor.is_sending_paused();
        self.email
            .send_approved_message(message_id, provider, paused)
            .await
    }

    pub async fn create_sequence(&self, campaign_id: &str, name: &str) -> DomainResult<Sequence> {
        self.sequences.create_sequence(campaign_id, name).await
    }

    pub async fn list_sequences(&self, campaign_id: Option<&str>) -> DomainResult<Vec<Sequence>> {
        self.email_repo.list_sequences(campaign_id).await
    }

    pub async fn add_sequence_step(
        &self,
        sequence_id: &str,
        step_order: i64,
        action_type: &str,
        delay_seconds: i64,
        configuration_json: Option<String>,
    ) -> DomainResult<SequenceStep> {
        self.sequences
            .add_step(sequence_id, step_order, action_type, delay_seconds, configuration_json)
            .await
    }

    pub async fn list_sequence_steps(&self, sequence_id: &str) -> DomainResult<Vec<SequenceStep>> {
        self.email_repo.list_sequence_steps(sequence_id).await
    }

    pub async fn enroll_contact(&self, sequence_id: &str, contact_id: &str) -> DomainResult<SequenceEnrollment> {
        self.sequences.enroll_contact(sequence_id, contact_id).await
    }

    pub async fn set_sequence_active(&self, sequence_id: &str, active: bool) -> DomainResult<()> {
        self.email_repo.set_sequence_active(sequence_id, active).await
    }

    // --- Unified Inbox ---

    pub async fn sync_inbox_account(&self, account_id: &str, limit: usize) -> DomainResult<usize> {
        let acct = self.email_repo.get_account(account_id).await?;
        let host = acct
            .imap_host
            .ok_or_else(|| DomainError::Validation("account missing imap_host".into()))?;
        let port = acct.imap_port.unwrap_or(993) as u16;
        let kc_ref = acct
            .keychain_reference
            .ok_or_else(|| DomainError::Security("account missing Keychain reference".into()))?;
        let client = ImapSyncClient::from_secret_store(
            ImapConfig {
                host,
                port,
                username: acct.email_address,
                keychain_reference: kc_ref,
            },
            self.secrets.as_ref(),
        )?;
        let fetched = client.fetch_unseen(limit).await?;
        let count = fetched.len();
        for mail in fetched {
            let contact_id = self.email_repo.find_contact_id_by_email(&mail.from).await?;
            let thread = EmailThread {
                id: format!("imap-{}", mail.uid),
                contact_id,
                provider_thread_id: Some(mail.message_id.clone()),
                subject: Some(mail.subject.clone()),
                last_message_at: Some(mail.received_at.clone()),
                status: "open".into(),
            };
            let inbound = InboundMessage {
                id: new_id(),
                thread_id: thread.id.clone(),
                provider_message_id: mail.message_id,
                sender: Some(mail.from),
                recipient: Some(mail.to),
                subject: Some(mail.subject),
                body_text: Some(mail.body_text),
                body_html: None,
                received_at: mail.received_at,
                classification: None,
                classification_confidence: None,
                requires_review: true,
            };
            let (cat, _) = self.inbox.ingest_reply(&thread, inbound).await?;
            self.bus.emit(
                events::EMAIL_REPLY_RECEIVED,
                serde_json::json!({ "thread_id": thread.id, "classification": cat.as_str() }),
            );
        }
        Ok(count)
    }

    pub async fn ingest_reply_message(
        &self,
        thread: &EmailThread,
        message: InboundMessage,
    ) -> DomainResult<(ReplyCategory, u64)> {
        self.inbox.ingest_reply(thread, message).await
    }

    pub async fn list_threads(&self, limit: i64) -> DomainResult<Vec<EmailThread>> {
        self.inbox.list_threads(limit).await
    }

    pub async fn get_thread_messages(&self, thread_id: &str) -> DomainResult<Vec<InboundMessage>> {
        self.inbox.get_thread_messages(thread_id).await
    }

    // --- CRM & Assets ---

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

    pub async fn complete_task(&self, id: &str) -> DomainResult<()> {
        self.crm_repo.complete_task(id).await
    }

    pub async fn add_note(&self, entity_type: String, entity_id: String, content: String) -> DomainResult<Note> {
        self.crm.add_note(entity_type, entity_id, content).await
    }

    pub async fn list_notes(&self, entity_type: &str, entity_id: &str) -> DomainResult<Vec<Note>> {
        self.crm_repo.list_notes(entity_type, entity_id).await
    }

    pub async fn register_video_asset(
        &self,
        name: String,
        external_url: String,
        thumbnail_path: Option<String>,
    ) -> DomainResult<Asset> {
        self.assets
            .register_video_link(name, external_url, thumbnail_path)
            .await
    }

    pub async fn import_asset_file(&self, source_path: &str, display_name: Option<String>) -> DomainResult<Asset> {
        let p = std::path::Path::new(source_path);
        let filename = p
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| DomainError::Validation("invalid file path".into()))?;
        let bytes = std::fs::read(p)
            .map_err(|e| DomainError::Storage(format!("failed reading asset file: {e}")))?;
        let dest = self.paths.attachments_dir.join(format!("{}-{filename}", new_id()));
        std::fs::write(&dest, &bytes)
            .map_err(|e| DomainError::Storage(format!("failed saving asset file: {e}")))?;
        self.assets
            .register_file_asset(
                display_name.unwrap_or_else(|| filename.to_string()),
                filename,
                &bytes,
                dest.display().to_string(),
            )
            .await
    }

    // --- Meetings & Calendar ---

    #[allow(clippy::too_many_arguments)]
    pub async fn schedule_meeting(
        &self,
        title: String,
        scheduled_at: String,
        duration_minutes: i64,
        contact_id: Option<String>,
        deal_id: Option<String>,
        meeting_url: Option<String>,
        notes: Option<String>,
    ) -> DomainResult<Meeting> {
        let meeting = Meeting {
            id: new_id(),
            deal_id,
            contact_id,
            title,
            scheduled_at,
            duration_minutes: duration_minutes.clamp(5, 480),
            meeting_url,
            status: "scheduled".into(),
            notes,
            created_at: now_iso(),
        };
        let saved = self.crm_repo.create_meeting(&meeting).await?;
        let _ = self
            .db
            .log_audit(
                "meeting_scheduled",
                Some("meeting"),
                Some(&saved.id),
                Some(serde_json::json!({ "title": saved.title, "scheduled_at": saved.scheduled_at })),
            )
            .await;
        Ok(saved)
    }

    pub async fn list_meetings(&self) -> DomainResult<Vec<Meeting>> {
        self.crm_repo.list_meetings().await
    }

    pub async fn update_meeting_status(&self, id: &str, status: &str) -> DomainResult<Meeting> {
        self.crm_repo.update_meeting_status(id, status).await
    }

    pub async fn delete_meeting(&self, id: &str) -> DomainResult<()> {
        self.crm_repo.delete_meeting(id).await
    }

    pub async fn get_booking_link(&self) -> Option<String> {
        self.agency_repo
            .get_setting("booking_link")
            .await
            .ok()
            .flatten()
            .and_then(|v| v.as_str().map(str::to_string))
    }

    pub async fn set_booking_link(&self, url: &str) -> DomainResult<()> {
        self.agency_repo
            .set_setting("booking_link", serde_json::json!(url.trim()))
            .await
    }

    /// Exports a meeting as an RFC 5545 `.ics` calendar file compatible with Apple/Google/Outlook Calendar.
    pub async fn export_meeting_ics(&self, meeting_id: &str) -> DomainResult<(String, String)> {
        let m = self.crm_repo.get_meeting(meeting_id).await?;
        let parsed = chrono::DateTime::parse_from_rfc3339(&m.scheduled_at)
            .map(|dt| dt.with_timezone(&chrono::Utc))
            .or_else(|_| {
                chrono::NaiveDateTime::parse_from_str(&m.scheduled_at, "%Y-%m-%dT%H:%M")
                    .map(|n| n.and_utc())
            })
            .unwrap_or_else(|_| chrono::Utc::now());
        let end = parsed + chrono::Duration::minutes(m.duration_minutes.max(15));
        let fmt = |d: chrono::DateTime<chrono::Utc>| d.format("%Y%m%dT%H%M%SZ").to_string();
        let esc = |s: &str| {
            s.replace('\\', "\\\\")
                .replace(';', "\\;")
                .replace(',', "\\,")
                .replace('\n', "\\n")
        };
        let desc = [m.notes.as_deref().unwrap_or(""), m.meeting_url.as_deref().unwrap_or("")]
            .iter()
            .filter(|s| !s.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join("\n");
        let ics = format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//AI Sales OS//Meetings//EN\r\nBEGIN:VEVENT\r\nUID:{}@ai-sales-os.local\r\nDTSTAMP:{}\r\nDTSTART:{}\r\nDTEND:{}\r\nSUMMARY:{}\r\nDESCRIPTION:{}\r\n{}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
            m.id,
            fmt(chrono::Utc::now()),
            fmt(parsed),
            fmt(end),
            esc(&m.title),
            esc(&desc),
            m.meeting_url
                .as_deref()
                .map(|u| format!("LOCATION:{}", esc(u)))
                .unwrap_or_default()
        );
        let out_path = self.paths.exports_dir.join(format!("meeting-{}.ics", m.id));
        std::fs::write(&out_path, &ics)
            .map_err(|e| DomainError::Storage(format!("failed writing .ics file: {e}")))?;
        Ok((out_path.display().to_string(), ics))
    }

    // --- AI Providers & Settings ---

    pub async fn list_ai_providers(&self) -> DomainResult<Vec<AiProviderConfig>> {
        self.agency_repo.list_ai_providers().await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn save_ai_provider(
        &self,
        id: Option<String>,
        name: String,
        provider_type: String,
        base_url: Option<String>,
        default_model: Option<String>,
        api_key: Option<String>,
        is_local: bool,
        enabled: bool,
    ) -> DomainResult<AiProviderConfig> {
        let provider_id = id.unwrap_or_else(new_id);
        let kc_ref = if let Some(key) = api_key.filter(|k| !k.trim().is_empty()) {
            let r = format!("ai/{provider_id}");
            self.secrets.set_secret(&r, &key)?;
            Some(r)
        } else {
            None
        };
        let cfg = AiProviderConfig {
            id: provider_id,
            name,
            provider_type,
            base_url,
            default_model,
            keychain_reference: kc_ref,
            is_local,
            enabled,
            created_at: now_iso(),
        };
        self.agency_repo.upsert_ai_provider(&cfg).await?;
        Ok(cfg)
    }

    pub async fn set_local_ai_enabled(&self, enabled: bool) -> DomainResult<()> {
        self.local_ai_enabled.store(enabled, Ordering::SeqCst);
        self.agency_repo
            .set_setting("local_ai_enabled", serde_json::json!(enabled))
            .await
    }

    pub async fn delete_ai_provider(&self, id: &str) -> DomainResult<()> {
        self.agency_repo.delete_ai_provider(id).await
    }

    pub async fn test_ai_provider(&self, id: &str) -> DomainResult<String> {
        use domain::{LlmProvider, LlmRequest};
        let providers = self.agency_repo.list_ai_providers().await?;
        let p = providers
            .into_iter()
            .find(|x| x.id == id)
            .ok_or_else(|| DomainError::NotFound { entity: "ai_provider".into(), id: id.into() })?;
        let api_key = if let Some(ref kc) = p.keychain_reference {
            get_secret_nonblocking(&self.secrets, kc).await
        } else {
            None
        };
        let base_url = p.base_url.unwrap_or_else(|| "https://api.openai.com/v1".into());
        let model = p.default_model.unwrap_or_else(|| "qwen/qwen3.8-27b".into());
        let client = ai_engine::OpenAiCompatibleProvider::new(&p.name, base_url, api_key, &model);
        let resp = tokio::time::timeout(
            Duration::from_secs(15),
            client.generate(LlmRequest {
                system_prompt: "Reply briefly.".into(),
                user_prompt: "Respond with OK".into(),
                model: Some(model.clone()),
                temperature: Some(0.0),
                max_tokens: Some(16),
                expect_json: false,
            }),
        )
        .await
        .map_err(|_| DomainError::Provider("AI provider test timed out after 15s".into()))??;
        Ok(format!("{} ({}) OK: {}", p.name, resp.model, resp.content.trim()))
    }

    // --- Jobs & Analytics ---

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

async fn reserve_metered_discovery_quota_at(
    db: &Database,
    source_id: &str,
    daily_cap: u64,
    monthly_cap: u64,
    today: &str,
    month: &str,
) -> Result<(u64, u64), String> {
    let key = format!("discovery_quota:{source_id}");
    let repo = AgencyRepo::new(db.clone());
    let cur = repo
        .get_setting(&key)
        .await
        .ok()
        .flatten()
        .unwrap_or_default();
    let day_count = if cur["day"].as_str() == Some(today) {
        cur["day_count"].as_u64().unwrap_or(0)
    } else {
        0
    };
    let month_count = if cur["month"].as_str() == Some(month) {
        cur["month_count"].as_u64().unwrap_or(0)
    } else {
        0
    };
    if day_count >= daily_cap {
        return Err(format!(
            "Free-tier guard paused Google Places ({day_count}/{daily_cap} today · {month_count}/{monthly_cap} this month) — resumes tomorrow UTC"
        ));
    }
    if month_count >= monthly_cap {
        return Err(format!(
            "Free-tier guard paused Google Places ({month_count}/{monthly_cap} this month) — resumes next month UTC"
        ));
    }
    let next_day = day_count + 1;
    let next_month = month_count + 1;
    let _ = repo
        .set_setting(
            &key,
            serde_json::json!({
                "day": today,
                "day_count": next_day,
                "month": month,
                "month_count": next_month,
            }),
        )
        .await;
    Ok((next_day, next_month))
}

async fn reserve_metered_discovery_quota(
    db: &Database,
    source_id: &str,
    daily_cap: u64,
    monthly_cap: u64,
) -> Result<(u64, u64), String> {
    let now = chrono::Utc::now();
    let today = now.format("%Y-%m-%d").to_string();
    let month = now.format("%Y-%m").to_string();
    reserve_metered_discovery_quota_at(db, source_id, daily_cap, monthly_cap, &today, &month).await
}

#[cfg(test)]
mod quota_tests {
    use super::*;

    #[tokio::test]
    async fn metered_discovery_guard_blocks_daily_and_monthly_caps_and_resets() {
        let db = Database::open_in_memory().await.unwrap();
        assert_eq!(reserve_metered_discovery_quota_at(&db, "s1", 2, 3, "2026-12-01", "2026-12").await, Ok((1, 1)));
        assert_eq!(reserve_metered_discovery_quota_at(&db, "s1", 2, 3, "2026-12-01", "2026-12").await, Ok((2, 2)));
        assert!(reserve_metered_discovery_quota_at(&db, "s1", 2, 3, "2026-12-01", "2026-12").await.is_err());
        // Next day resets day_count but preserves month_count.
        assert_eq!(reserve_metered_discovery_quota_at(&db, "s1", 2, 3, "2026-12-02", "2026-12").await, Ok((1, 3)));
        assert!(reserve_metered_discovery_quota_at(&db, "s1", 2, 3, "2026-12-02", "2026-12").await.is_err());
        // Next month resets both.
        assert_eq!(reserve_metered_discovery_quota_at(&db, "s1", 2, 3, "2027-01-01", "2027-01").await, Ok((1, 1)));
    }
}

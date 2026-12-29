use ai_engine::OpenAiCompatibleProvider;
use crawler::{is_role_based_email, match_email_to_person, WebCrawler};
use database::{AgencyRepo, CompanyRepo, ContactRepo, Database, EmailRepo, ResearchRepo};
use discovery::{discover_decision_makers_via_serper, discover_public_emails_via_serper};
use domain::{
    new_id, now_iso, Company, Contact, DomainResult, EvidenceType, LlmProvider, LlmRequest,
    Opportunity, ResearchEvidence, ResearchReport,
};
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuyerDossier {
    pub business_summary: String,
    pub pain_point: String,
    pub pitch_summary: String,
    pub buyer_reason: String,
    pub best_service_category: String,
    #[serde(default = "default_true")]
    pub is_qualified: bool,
    #[serde(default)]
    pub fit_score: Option<f64>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Default)]
pub struct ExternalEnrichmentConfig {
    /// Optional configured cloud LLM provider: (provider_name, base_url, api_key, model).
    pub cloud_llm: Option<(String, String, String, String)>,
    /// Optional Serper.dev API key for public CEO/Founder/CTO search lookup.
    pub serper_api_key: Option<String>,
    /// Whether local Ollama fallback is allowed (respects user toggle & memory pressure).
    pub allow_local_ollama: bool,
}

#[derive(Debug, Clone)]
struct DiscoveredPerson {
    name: String,
    title: String,
    linkedin_url: Option<String>,
}

/// Checks whether a local Ollama server is running and returns the first installed model name.
pub async fn detect_local_ollama_model() -> Option<String> {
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
    body["models"]
        .as_array()?
        .first()?
        .get("name")?
        .as_str()
        .map(str::to_string)
}

fn build_qualification_prompt(
    company: &Company,
    overview: &str,
    tech: &[String],
    growth: &[String],
    people: &[DiscoveredPerson],
    direct_email_count: usize,
    role_email_count: usize,
) -> String {
    let people_summary = if people.is_empty() {
        "none found yet".to_string()
    } else {
        people
            .iter()
            .map(|p| format!("{} ({})", p.name, p.title))
            .collect::<Vec<_>>()
            .join(", ")
    };
    format!(
        "Analyze ONLY the verified public observations below. Never invent revenue or internal facts. \
Evaluate honestly whether this company is a quality potential buyer for B2B software/AI automation services. \
NOTE: Leads with ONLY generic shared inboxes (info@, hello@, sales@) and NO named decision-maker should score noticeably lower than leads with reachable founders/CEOs/CTOs and direct emails. \
Return ONLY valid JSON with keys: business_summary, pain_point, pitch_summary, buyer_reason, best_service_category, is_qualified (boolean), fit_score (number 0-100).\n\
Company: {}\nWebsite: {}\nIndustry: {}\nLocation: {} {}\nOverview: {}\nTech observed: {:?}\nGrowth signals: {:?}\nDecision-makers found: {}\nDirect personal emails found: {}\nGeneric/role-only emails found: {}",
        company.name,
        company.website.as_deref().unwrap_or(""),
        company.industry.as_deref().unwrap_or("unknown"),
        company.city.as_deref().unwrap_or(""),
        company.country.as_deref().unwrap_or(""),
        overview.chars().take(1200).collect::<String>(),
        tech,
        growth,
        people_summary,
        direct_email_count,
        role_email_count
    )
}

fn extract_json_dossier(raw: &str) -> Option<BuyerDossier> {
    let trimmed = raw.trim();
    if let Ok(d) = serde_json::from_str::<BuyerDossier>(trimmed) {
        return Some(d);
    }
    // Strip markdown code fences if a cloud model wraps JSON in ```json ... ```
    let start = trimmed.find('{')?;
    let end = trimmed.rfind('}')?;
    if end > start {
        return serde_json::from_str::<BuyerDossier>(&trimmed[start..=end]).ok();
    }
    None
}

async fn synthesize_with_cloud_llm(
    provider_name: &str,
    base_url: &str,
    api_key: &str,
    model: &str,
    prompt: &str,
) -> Option<BuyerDossier> {
    let provider = OpenAiCompatibleProvider::new(
        provider_name,
        base_url,
        Some(api_key.to_string()),
        model,
    );
    let resp = tokio::time::timeout(
        Duration::from_secs(20),
        provider.generate(LlmRequest {
            system_prompt: "You are an objective B2B sales research analyst. Return ONLY valid JSON matching the requested schema, with no extra commentary.".into(),
            user_prompt: prompt.to_string(),
            model: Some(model.to_string()),
            temperature: Some(0.15),
            max_tokens: Some(700),
            expect_json: true,
        }),
    )
    .await
    .map_err(|_| {
        tracing::warn!(provider = provider_name, model = model, "cloud llm synthesis timed out");
    })
    .ok()?
    .map_err(|e| {
        tracing::warn!(provider = provider_name, model = model, error = %e, "cloud llm synthesis failed");
    })
    .ok()?;
    let parsed = extract_json_dossier(&resp.content);
    if parsed.is_none() {
        tracing::warn!(provider = provider_name, model = model, "cloud llm returned non-JSON dossier");
    }
    parsed
}

async fn synthesize_with_ollama(model: &str, prompt: &str) -> Option<BuyerDossier> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .ok()?;
    let resp = client
        .post("http://127.0.0.1:11434/api/generate")
        .json(&serde_json::json!({
            "model": model,
            "prompt": prompt,
            "stream": false,
            "format": "json"
        }))
        .send()
        .await
        .ok()?;
    let body: serde_json::Value = resp.json().await.ok()?;
    let raw = body["response"].as_str()?;
    extract_json_dossier(raw)
}

/// Evidence-grounded deterministic dossier synthesis (works offline with zero API keys).
pub fn synthesize_deterministic_dossier(
    company: &Company,
    overview: &str,
    tech: &[String],
    growth: &[String],
) -> BuyerDossier {
    let ind = company.industry.as_deref().unwrap_or("B2B company");
    let loc = match (company.city.as_deref(), company.country.as_deref()) {
        (Some(c), Some(co)) => format!("{c}, {co}"),
        (None, Some(co)) => co.to_string(),
        _ => "global market".into(),
    };
    let business_summary = if overview.trim().len() >= 20 {
        overview.trim().chars().take(360).collect()
    } else {
        format!("{} is a {} operating in {}.", company.name, ind, loc)
    };

    let text_lc = format!("{} {} {:?}", ind, overview, tech).to_ascii_lowercase();
    let (best_service_category, pain_point, pitch_summary) = if text_lc.contains("shopify")
        || text_lc.contains("ecommerce")
        || text_lc.contains("store")
    {
        (
            "ai_agents_automation",
            format!("Potential hypothesis: {} may have manual customer support, order triage, or catalog enrichment workflows as order volume grows.", company.name),
            "Propose an AI support & order-automation pilot paired with analytics dashboards to reduce manual ops.".into(),
        )
    } else if text_lc.contains("logistics") || text_lc.contains("freight") || text_lc.contains("manufacturing") {
        (
            "ai_agents_automation",
            format!("Potential hypothesis: {} likely coordinates document-heavy workflows, vendor updates, or scheduling that can be automated.", company.name),
            "Offer workflow automation agents and ERP/API integrations to eliminate repetitive back-office data entry.".into(),
        )
    } else if text_lc.contains("data") || text_lc.contains("analytics") || text_lc.contains("api") || text_lc.contains("saas") {
        (
            "ai_integration_llm",
            format!("Potential hypothesis: {} may benefit from embedded LLM features, automated data pipelines, or faster customer integrations.", company.name),
            "Pitch AI/LLM feature integration, RAG assistants, or reliable API/ETL engineering to accelerate their roadmap.".into(),
        )
    } else if text_lc.contains("wordpress") || text_lc.contains("webflow") {
        (
            "web_mobile_apps",
            format!("Potential hypothesis: {} uses {} — modernizing performance, interactive tools, or backend automation could lift lead conversion.", company.name, tech.first().map(String::as_str).unwrap_or("CMS")),
            "Offer a fast modern web/app upgrade plus automated lead capture & CRM workflow integrations.".into(),
        )
    } else {
        (
            "custom_software_saas",
            format!("Potential hypothesis: As a {} business, {} likely has internal reporting or client-onboarding tasks suitable for automation.", ind, company.name),
            "Propose a focused discovery audit identifying 1–2 high-ROI automation or custom software quick wins.".into(),
        )
    };

    let mut reasons = Vec::new();
    if company.website.is_some() {
        reasons.push("Active public business website".to_string());
    }
    if !tech.is_empty() {
        reasons.push(format!("Observable stack: {}", tech.join(", ")));
    }
    if !growth.is_empty() {
        reasons.push(format!("Growth signals: {}", growth.join(", ")));
    }
    if let Some(ref sz) = company.employee_range {
        reasons.push(format!("Company size: {sz}"));
    }
    if let Some(ref src) = company.collection_source {
        reasons.push(format!("Verified via {src}"));
    }
    let buyer_reason = if reasons.is_empty() {
        "Matches target software/AI services profile; requires human review.".into()
    } else {
        reasons.join(" · ")
    };

    BuyerDossier {
        business_summary,
        pain_point,
        pitch_summary,
        buyer_reason,
        best_service_category: best_service_category.into(),
        is_qualified: company.website.is_some(),
        fit_score: None,
    }
}

pub struct CompanyIntelligenceService {
    agency_repo: AgencyRepo,
    company_repo: CompanyRepo,
    contact_repo: ContactRepo,
    email_repo: EmailRepo,
    research_repo: ResearchRepo,
    crawler: WebCrawler,
}

impl CompanyIntelligenceService {
    pub fn new(db: Database) -> DomainResult<Self> {
        Ok(Self {
            agency_repo: AgencyRepo::new(db.clone()),
            company_repo: CompanyRepo::new(db.clone()),
            contact_repo: ContactRepo::new(db.clone()),
            email_repo: EmailRepo::new(db.clone()),
            research_repo: ResearchRepo::new(db),
            crawler: WebCrawler::default_mac()?,
        })
    }

    /// Backwards-compatible default research call (allows local Ollama if already running).
    pub async fn research_company(&self, company_id: &str) -> DomainResult<ResearchReport> {
        self.research_company_with_config(
            company_id,
            ExternalEnrichmentConfig {
                cloud_llm: None,
                serper_api_key: None,
                allow_local_ollama: true,
            },
        )
        .await
    }

    /// Deep multi-page research:
    /// 1. Crawls homepage + up to 5 prioritized public subpages (/team, /leadership, /founders, /impressum, /about, /contact)
    /// 2. Extracts named real people (JSON-LD + DOM leadership cards + prose patterns) + public LinkedIn URLs
    /// 3. Optionally queries Serper.dev Google Search API for CEO/Founder/CTO public LinkedIn profiles
    /// 4. Orders direct personal emails ahead of generic `info@`/`hello@`/`sales@` mailboxes
    /// 5. Scores leads strongly in favor of real reachable people (generic-inbox-only leads are capped low!)
    /// 6. Synthesizes buyer dossier via Cloud AI (Groq/OpenAI/xAI) -> Local Ollama -> Deterministic synthesizer
    pub async fn research_company_with_config(
        &self,
        company_id: &str,
        cfg: ExternalEnrichmentConfig,
    ) -> DomainResult<ResearchReport> {
        let company = self.company_repo.get(company_id).await?;
        let report_id = new_id();
        let now = now_iso();
        let mut overview = company.description.clone().unwrap_or_default();
        let mut status = "completed".to_string();
        let mut collected_evidence = Vec::new();
        let mut emails: Vec<String> = Vec::new();
        let mut phones: Vec<String> = Vec::new();
        let mut tech: Vec<String> = Vec::new();
        let mut growth: Vec<String> = Vec::new();
        let mut people: Vec<DiscoveredPerson> = Vec::new();
        let mut site_linkedin_profiles: Vec<String> = Vec::new();

        let push_person = |list: &mut Vec<DiscoveredPerson>, name: String, title: String, linkedin: Option<String>| {
            if let Some(existing) = list.iter_mut().find(|p| p.name.eq_ignore_ascii_case(&name)) {
                if existing.linkedin_url.is_none() {
                    existing.linkedin_url = linkedin;
                }
                if existing.title == "Leadership" && title != "Leadership" {
                    existing.title = title;
                }
                return;
            }
            if list.len() < 12 {
                list.push(DiscoveredPerson {
                    name,
                    title,
                    linkedin_url: linkedin,
                });
            }
        };

        if let Some(ref url) = company.website {
            match self.crawler.fetch_page(url).await {
                Ok(home) => {
                    if let Some(desc) = home.meta_description {
                        overview = desc;
                    } else if let Some(title) = home.title {
                        if overview.is_empty() {
                            overview = title;
                        }
                    }
                    let subpages = home.subpage_urls.clone();
                    for e in home.emails_found {
                        if !emails.contains(&e) {
                            emails.push(e);
                        }
                    }
                    for p in home.phones_found {
                        if !phones.contains(&p) {
                            phones.push(p);
                        }
                    }
                    for t in home.tech_signals {
                        if !tech.contains(&t) {
                            tech.push(t);
                        }
                    }
                    for g in home.growth_signals {
                        if !growth.contains(&g) {
                            growth.push(g);
                        }
                    }
                    for (name, title) in home.decision_makers {
                        push_person(&mut people, name, title, None);
                    }
                    for li in home.linkedin_profiles {
                        if !site_linkedin_profiles.contains(&li) {
                            site_linkedin_profiles.push(li);
                        }
                    }
                    collected_evidence.push(ResearchEvidence {
                        id: new_id(),
                        report_id: report_id.clone(),
                        finding_type: "website_overview".into(),
                        statement: overview.clone(),
                        source_url: home.url,
                        excerpt: Some(home.text_content.chars().take(400).collect()),
                        confidence: Some(0.9),
                        evidence_type: EvidenceType::VerifiedObservation.as_str().into(),
                        captured_at: now.clone(),
                    });

                    // Follow up to 5 prioritized public subpages (team, leadership, founders, impressum first!)
                    for sub_url in subpages.into_iter().take(5) {
                        if let Ok(sub) = self.crawler.fetch_page(&sub_url).await {
                            for e in sub.emails_found {
                                if !emails.contains(&e) {
                                    emails.push(e);
                                }
                            }
                            for p in sub.phones_found {
                                if !phones.contains(&p) {
                                    phones.push(p);
                                }
                            }
                            for t in sub.tech_signals {
                                if !tech.contains(&t) {
                                    tech.push(t);
                                }
                            }
                            for g in sub.growth_signals {
                                if !growth.contains(&g) {
                                    growth.push(g);
                                }
                            }
                            for (name, title) in sub.decision_makers {
                                push_person(&mut people, name, title, None);
                            }
                            for li in sub.linkedin_profiles {
                                if !site_linkedin_profiles.contains(&li) {
                                    site_linkedin_profiles.push(li);
                                }
                            }
                        }
                    }
                }
                Err(err) => {
                    status = "partial".to_string();
                    overview = format!("{} (Website fetch partial: {err})", overview).trim().to_string();
                }
            }
        }

        // Attach public LinkedIn URLs found directly on the website when slug matches a discovered name
        for p in &mut people {
            if p.linkedin_url.is_none() {
                let slug_hint = p
                    .name
                    .to_ascii_lowercase()
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join("-");
                if let Some(matched) = site_linkedin_profiles
                    .iter()
                    .find(|u| u.to_ascii_lowercase().contains(&slug_hint))
                {
                    p.linkedin_url = Some(matched.clone());
                }
            }
        }

        // If Serper API key is configured and fewer than 2 real decision-makers were found,
        // query Serper for public CEO / Founder / CTO search results (zero LinkedIn scraping).
        if people.len() < 2 {
            if let Some(ref serper_key) = cfg.serper_api_key {
                if let Ok(found_dm) = discover_decision_makers_via_serper(
                    serper_key,
                    &company.name,
                    company.primary_domain.as_deref(),
                    5,
                )
                .await
                {
                    for dm in found_dm {
                        collected_evidence.push(ResearchEvidence {
                            id: new_id(),
                            report_id: report_id.clone(),
                            finding_type: "decision_maker_search".into(),
                            statement: format!("{} — {} (public search listing)", dm.full_name, dm.job_title),
                            source_url: dm.linkedin_url.clone(),
                            excerpt: dm.source_snippet,
                            confidence: Some(0.82),
                            evidence_type: EvidenceType::VerifiedObservation.as_str().into(),
                            captured_at: now.clone(),
                        });
                        push_person(&mut people, dm.full_name, dm.job_title, Some(dm.linkedin_url));
                    }
                }
            }
        }

        // Always keep personal/direct emails strictly ahead of generic info@/hello@/sales@ mailboxes
        emails.sort_by_key(|e| is_role_based_email(e));

        // If no direct personal email was found on the company site itself, use permitted Serper
        // public web search to find publicly published executive/personal emails on @<domain>.
        let has_direct_yet = emails.iter().any(|e| !is_role_based_email(e));
        if !has_direct_yet {
            if let (Some(ref serper_key), Some(ref dom)) = (&cfg.serper_api_key, &company.primary_domain) {
                if let Ok(web_emails) = discover_public_emails_via_serper(serper_key, dom, None, 6).await {
                    for e in web_emails {
                        if !emails.contains(&e) {
                            emails.push(e);
                        }
                    }
                }
                // Targeted lookup for top 2 discovered named decision-makers (zero guessing)
                for person in people.iter().take(2) {
                    if let Ok(person_emails) =
                        discover_public_emails_via_serper(serper_key, dom, Some(&person.name), 4).await
                    {
                        for e in person_emails {
                            if !emails.contains(&e) {
                                emails.push(e);
                            }
                        }
                    }
                }
                emails.sort_by_key(|e| is_role_based_email(e));
            }
        }

        let direct_emails: Vec<String> = emails
            .iter()
            .filter(|e| !is_role_based_email(e))
            .cloned()
            .collect();
        let role_emails: Vec<String> = emails
            .iter()
            .filter(|e| is_role_based_email(e))
            .cloned()
            .collect();

        let primary_email = direct_emails
            .first()
            .cloned()
            .or_else(|| role_emails.first().cloned());
        let primary_phone = phones.first().cloned();

        // Save named decision-makers (matched to their direct personal email when available, never blindly to info@!)
        let mut used_emails = std::collections::HashSet::new();
        for person in people.iter().take(6) {
            if self
                .email_repo
                .find_contact_id_by_name(&company.id, &person.name)
                .await
                .ok()
                .flatten()
                .is_some()
            {
                continue;
            }
            let matched_email = match_email_to_person(&person.name, &direct_emails)
                .filter(|em| used_emails.insert(em.clone()));
            if let Some(ref em) = matched_email {
                if self.email_repo.find_contact_id_by_email(em).await.ok().flatten().is_some() {
                    continue;
                }
            }
            let parts: Vec<&str> = person.name.split_whitespace().collect();
            let first_name = parts.first().map(|s| s.to_string());
            let last_name = if parts.len() >= 2 {
                Some(parts[1..].join(" "))
            } else {
                None
            };
            let _ = self
                .contact_repo
                .create(&Contact {
                    id: new_id(),
                    company_id: company.id.clone(),
                    first_name,
                    last_name,
                    full_name: Some(person.name.clone()),
                    job_title: Some(person.title.clone()),
                    seniority: Some(classify_title(&person.title).into()),
                    email: matched_email,
                    email_status: Some("unverified".into()),
                    phone: primary_phone.clone(),
                    linkedin_url: person.linkedin_url.clone(),
                    country: company.country.clone(),
                    created_at: now.clone(),
                    updated_at: now.clone(),
                })
                .await;
        }

        // Save unmatched direct personal emails next
        for em in direct_emails.iter().take(4) {
            if used_emails.contains(em)
                || self.email_repo.find_contact_id_by_email(em).await.ok().flatten().is_some()
            {
                continue;
            }
            let _ = self
                .contact_repo
                .create(&Contact {
                    id: new_id(),
                    company_id: company.id.clone(),
                    first_name: None,
                    last_name: None,
                    full_name: Some(em.split('@').next().unwrap_or("Contact").to_string()),
                    job_title: Some("Direct Contact".into()),
                    seniority: Some("individual".into()),
                    email: Some(em.clone()),
                    email_status: Some("unverified".into()),
                    phone: primary_phone.clone(),
                    linkedin_url: None,
                    country: company.country.clone(),
                    created_at: now.clone(),
                    updated_at: now.clone(),
                })
                .await;
        }

        // Only save 1 generic/role inbox as a last-resort fallback, explicitly marked as low-priority
        if direct_emails.is_empty() && people.is_empty() {
            if let Some(em) = role_emails.first() {
                if self.email_repo.find_contact_id_by_email(em).await.ok().flatten().is_none() {
                    let _ = self
                        .contact_repo
                        .create(&Contact {
                            id: new_id(),
                            company_id: company.id.clone(),
                            first_name: None,
                            last_name: None,
                            full_name: Some(em.split('@').next().unwrap_or("Inbox").to_string()),
                            job_title: Some("Generic / Role Inbox".into()),
                            seniority: Some("unknown".into()),
                            email: Some(em.clone()),
                            email_status: Some("unverified".into()),
                            phone: primary_phone.clone(),
                            linkedin_url: None,
                            country: company.country.clone(),
                            created_at: now.clone(),
                            updated_at: now.clone(),
                        })
                        .await;
                }
            }
        }

        let prompt = build_qualification_prompt(
            &company,
            &overview,
            &tech,
            &growth,
            &people,
            direct_emails.len(),
            role_emails.len(),
        );

        // AI reasoning priority: Cloud AI (Groq/OpenAI/xAI) -> Local Ollama -> Deterministic synthesizer
        let mut dossier_source = "deterministic";
        let mut dossier = None;
        if let Some((ref pname, ref base_url, ref api_key, ref model)) = cfg.cloud_llm {
            if let Some(d) = synthesize_with_cloud_llm(pname, base_url, api_key, model, &prompt).await {
                dossier = Some(d);
                dossier_source = pname.as_str();
            }
        }
        if dossier.is_none() && cfg.allow_local_ollama {
            if let Some(model) = detect_local_ollama_model().await {
                if let Some(d) = synthesize_with_ollama(&model, &prompt).await {
                    dossier = Some(d);
                    dossier_source = "ollama_local";
                }
            }
        }
        let dossier = dossier.unwrap_or_else(|| {
            synthesize_deterministic_dossier(&company, &overview, &tech, &growth)
        });

        let report = ResearchReport {
            id: report_id,
            company_id: company.id.clone(),
            status,
            summary: Some(dossier.business_summary.clone()),
            business_model: Some(format!("{} (via {})", dossier.best_service_category, dossier_source)),
            products_json: None,
            technology_json: Some(serde_json::to_string(&tech).unwrap_or_else(|_| "[]".into())),
            growth_signals_json: Some(serde_json::to_string(&growth).unwrap_or_else(|_| "[]".into())),
            pain_points_json: Some(serde_json::json!([dossier.pain_point]).to_string()),
            research_version: 3,
            created_at: now.clone(),
            completed_at: Some(now),
        };
        self.research_repo.save_report(&report).await?;
        let mut evidence_ids = Vec::new();
        for ev in &collected_evidence {
            if ev.evidence_type == EvidenceType::VerifiedObservation.as_str() {
                evidence_ids.push(ev.id.clone());
            }
            self.research_repo.add_evidence(ev).await?;
        }

        // People-first lead scoring: generic info@/hello@ mailboxes do NOT earn high scores!
        let has_decision_maker = !people.is_empty();
        let has_direct_email = !direct_emails.is_empty();
        let has_role_only = !has_direct_email && !role_emails.is_empty();
        let has_linkedin = people.iter().any(|p| p.linkedin_url.is_some());

        let mut score = company.lead_score.clamp(25.0, 35.0);
        if company.website.is_some() {
            score += 5.0;
        }
        if has_decision_maker {
            score += 22.0;
        }
        if has_direct_email {
            score += 20.0;
        } else if has_role_only {
            score += 3.0; // Default shared inboxes get minimal credit
        }
        if has_linkedin {
            score += 7.0;
        }
        if primary_phone.is_some() {
            score += 8.0;
        }
        if !growth.is_empty() {
            score += 10.0;
        }
        if !tech.is_empty() {
            score += 5.0;
        }

        // Cap generic-only companies so real decision-maker leads always rise to the top.
        if !has_decision_maker && !has_direct_email {
            score = score.min(52.0);
        }

        // Blend AI qualification reasoning score if available
        let mut final_score = if let Some(fit) = dossier.fit_score {
            ((score + fit.clamp(0.0, 100.0)) / 2.0).clamp(0.0, 100.0)
        } else {
            score.min(100.0)
        };
        if !has_decision_maker && !has_direct_email {
            final_score = final_score.min(55.0);
        }

        let next_status = if !dossier.is_qualified || final_score < 35.0 {
            "low_fit"
        } else {
            "researched"
        };
        self.company_repo
            .save_dossier(
                &company.id,
                primary_phone.as_deref(),
                primary_email.as_deref(),
                Some(&dossier.business_summary),
                Some(&dossier.pain_point),
                Some(&dossier.pitch_summary),
                Some(&dossier.buyer_reason),
                final_score,
                next_status,
            )
            .await?;

        // Automatically create a linked, evidence-backed Opportunity for qualified companies
        if next_status != "low_fit" {
            if let Ok(services) = self.agency_repo.list_services().await {
                let matched_service = services
                    .iter()
                    .find(|s| s.category == dossier.best_service_category)
                    .or_else(|| services.first());
                if let Some(svc) = matched_service {
                    let exists = self
                        .research_repo
                        .has_opportunity_for_company_service(&company.id, &svc.id)
                        .await
                        .unwrap_or(false);
                    if !exists {
                        let evidence_score = (evidence_ids.len() as f64 / 3.0).min(1.0);
                        let opp_status = if !evidence_ids.is_empty() && final_score >= 60.0 {
                            "qualified"
                        } else {
                            "needs_review"
                        };
                        let ts = now_iso();
                        let opp = Opportunity {
                            id: new_id(),
                            company_id: company.id.clone(),
                            service_id: svc.id.clone(),
                            title: format!("{} — {}", svc.name, company.name),
                            problem_hypothesis: Some(dossier.pain_point.clone()),
                            proposed_solution: Some(dossier.pitch_summary.clone()),
                            relevance_score: (final_score / 100.0).clamp(0.0, 1.0),
                            evidence_score,
                            estimated_value: svc.pricing_guidance.clone(),
                            status: opp_status.into(),
                            created_at: ts.clone(),
                            updated_at: ts,
                        };
                        let _ = self.research_repo.save_opportunity(&opp, &evidence_ids).await;
                    }
                }
            }
        }

        Ok(report)
    }

    pub async fn latest_report(&self, company_id: &str) -> DomainResult<Option<ResearchReport>> {
        self.research_repo.latest_report(company_id).await
    }
}

fn classify_title(title: &str) -> &'static str {
    let t = title.to_ascii_lowercase();
    let has = |w: &str| t.split(|c: char| !c.is_ascii_alphanumeric()).any(|tok| tok == w);
    if t.contains("founder") || has("ceo") || has("cto") || has("coo") || has("cfo") || has("owner") || t.contains("geschäftsführer") || t.contains("managing director") {
        "c_level"
    } else if has("vp") || t.contains("head of") {
        "vp"
    } else if has("director") {
        "director"
    } else if has("manager") || has("lead") {
        "manager"
    } else {
        "individual"
    }
}

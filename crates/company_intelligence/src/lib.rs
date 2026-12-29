use crawler::WebCrawler;
use database::{CompanyRepo, ContactRepo, Database, EmailRepo, ResearchRepo};
use domain::{
    new_id, now_iso, Company, Contact, DomainResult, EvidenceType, ResearchEvidence, ResearchReport,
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

/// Checks whether a local Ollama server is running and returns the first installed model name.
pub async fn detect_local_ollama_model() -> Option<String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_millis(800))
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

async fn synthesize_with_ollama(
    model: &str,
    company: &Company,
    overview: &str,
    tech: &[String],
    growth: &[String],
) -> Option<BuyerDossier> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(25))
        .build()
        .ok()?;
    let prompt = format!(
        "Analyze ONLY the verified public observations below. Never invent revenue or internal facts. \
Evaluate honestly whether this company is a quality potential buyer for B2B software/AI automation services. \
Return ONLY valid JSON with keys: business_summary, pain_point, pitch_summary, buyer_reason, best_service_category, is_qualified (boolean), fit_score (number 0-100).\n\
Company: {}\nWebsite: {}\nIndustry: {}\nLocation: {} {}\nOverview: {}\nTech observed: {:?}\nGrowth signals: {:?}",
        company.name,
        company.website.as_deref().unwrap_or(""),
        company.industry.as_deref().unwrap_or("unknown"),
        company.city.as_deref().unwrap_or(""),
        company.country.as_deref().unwrap_or(""),
        overview.chars().take(1200).collect::<String>(),
        tech,
        growth
    );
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
    serde_json::from_str::<BuyerDossier>(raw).ok()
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
    company_repo: CompanyRepo,
    contact_repo: ContactRepo,
    email_repo: EmailRepo,
    research_repo: ResearchRepo,
    crawler: WebCrawler,
}

impl CompanyIntelligenceService {
    pub fn new(db: Database) -> DomainResult<Self> {
        Ok(Self {
            company_repo: CompanyRepo::new(db.clone()),
            contact_repo: ContactRepo::new(db.clone()),
            email_repo: EmailRepo::new(db.clone()),
            research_repo: ResearchRepo::new(db),
            crawler: WebCrawler::default_mac()?,
        })
    }

    /// Deep multi-page research: crawls homepage + up to 3 public subpages (/contact, /about, /team, /careers),
    /// extracts clean emails, phone numbers, tech/growth signals, JSON-LD decision-makers,
    /// saves contacts, synthesizes buyer dossier (using optional local Ollama if running), and stores evidence.
    pub async fn research_company(&self, company_id: &str) -> DomainResult<ResearchReport> {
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
        let mut people: Vec<(String, String)> = Vec::new();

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
                    people.extend(home.decision_makers);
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

                    // Follow up to 3 relevant public subpages (/contact, /about, /team, /careers)
                    for sub_url in subpages.into_iter().take(3) {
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
                            people.extend(sub.decision_makers);
                        }
                    }
                }
                Err(err) => {
                    status = "partial".to_string();
                    overview = format!("{} (Website fetch partial: {err})", overview).trim().to_string();
                }
            }
        }

        let primary_email = emails.first().cloned();
        let primary_phone = phones.first().cloned();

        // Save discovered decision-makers & public emails as contacts (deduplicated by email AND name)
        for (idx, (person_name, title)) in people.iter().take(5).enumerate() {
            if self
                .email_repo
                .find_contact_id_by_name(&company.id, person_name)
                .await
                .ok()
                .flatten()
                .is_some()
            {
                continue;
            }
            let assigned_email = if idx == 0 { primary_email.clone() } else { None };
            if let Some(ref em) = assigned_email {
                if self.email_repo.find_contact_id_by_email(em).await.ok().flatten().is_some() {
                    continue;
                }
            }
            let _ = self
                .contact_repo
                .create(&Contact {
                    id: new_id(),
                    company_id: company.id.clone(),
                    first_name: person_name.split_whitespace().next().map(str::to_string),
                    last_name: None,
                    full_name: Some(person_name.clone()),
                    job_title: Some(title.clone()),
                    seniority: Some(classify_title(title).into()),
                    email: assigned_email,
                    email_status: Some("unverified".into()),
                    phone: primary_phone.clone(),
                    linkedin_url: None,
                    country: company.country.clone(),
                    created_at: now.clone(),
                    updated_at: now.clone(),
                })
                .await;
        }
        // If no named person found, save discovered public emails so outreach still has a contact row
        for em in emails.iter().take(3) {
            if self.email_repo.find_contact_id_by_email(em).await.ok().flatten().is_some() {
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
                    job_title: Some("Public Contact".into()),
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

        // Synthesize buyer dossier: use local Ollama automatically if running, else deterministic evidence-based synthesizer
        let dossier = if let Some(model) = detect_local_ollama_model().await {
            synthesize_with_ollama(&model, &company, &overview, &tech, &growth)
                .await
                .unwrap_or_else(|| synthesize_deterministic_dossier(&company, &overview, &tech, &growth))
        } else {
            synthesize_deterministic_dossier(&company, &overview, &tech, &growth)
        };

        let report = ResearchReport {
            id: report_id,
            company_id: company.id.clone(),
            status,
            summary: Some(dossier.business_summary.clone()),
            business_model: Some(dossier.best_service_category.clone()),
            products_json: None,
            technology_json: Some(serde_json::to_string(&tech).unwrap_or_else(|_| "[]".into())),
            growth_signals_json: Some(serde_json::to_string(&growth).unwrap_or_else(|_| "[]".into())),
            pain_points_json: Some(serde_json::json!([dossier.pain_point]).to_string()),
            research_version: 2,
            created_at: now.clone(),
            completed_at: Some(now),
        };
        self.research_repo.save_report(&report).await?;
        for ev in collected_evidence {
            self.research_repo.add_evidence(&ev).await?;
        }

        // Upgrade company lead score based on richness of real contact/evidence data
        let mut score = company.lead_score.max(40.0);
        if primary_email.is_some() {
            score += 15.0;
        }
        if primary_phone.is_some() {
            score += 10.0;
        }
        if !people.is_empty() {
            score += 10.0;
        }
        if !growth.is_empty() {
            score += 10.0;
        }
        if !tech.is_empty() {
            score += 5.0;
        }
        // Blend Ollama qualification reasoning score if available
        let final_score = if let Some(fit) = dossier.fit_score {
            ((score + fit.clamp(0.0, 100.0)) / 2.0).clamp(0.0, 100.0)
        } else {
            score.min(100.0)
        };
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

        Ok(report)
    }

    pub async fn latest_report(&self, company_id: &str) -> DomainResult<Option<ResearchReport>> {
        self.research_repo.latest_report(company_id).await
    }
}

fn classify_title(title: &str) -> &'static str {
    let t = title.to_ascii_lowercase();
    let has = |w: &str| t.split(|c: char| !c.is_ascii_alphanumeric()).any(|tok| tok == w);
    if t.contains("founder") || has("ceo") || has("cto") || has("coo") || has("cfo") || has("owner") {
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

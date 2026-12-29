use crawler::WebCrawler;
use database::{CompanyRepo, Database, ResearchRepo};
use domain::{new_id, now_iso, DomainResult, EvidenceType, ResearchEvidence, ResearchReport};

pub struct CompanyIntelligenceService {
    company_repo: CompanyRepo,
    research_repo: ResearchRepo,
    crawler: WebCrawler,
}

impl CompanyIntelligenceService {
    pub fn new(db: Database) -> DomainResult<Self> {
        Ok(Self {
            company_repo: CompanyRepo::new(db.clone()),
            research_repo: ResearchRepo::new(db),
            crawler: WebCrawler::default_mac()?,
        })
    }

    pub async fn research_company(&self, company_id: &str) -> DomainResult<ResearchReport> {
        let company = self.company_repo.get(company_id).await?;
        let report_id = new_id();
        let now = now_iso();
        let mut summary = company.description.clone().unwrap_or_default();
        let mut status = "completed".to_string();
        let mut collected_evidence = Vec::new();

        if let Some(ref url) = company.website {
            match self.crawler.fetch_page(url).await {
                Ok(page) => {
                    if let Some(desc) = page.meta_description {
                        summary = desc;
                    } else if let Some(title) = page.title {
                        summary = title;
                    }
                    collected_evidence.push(ResearchEvidence {
                        id: new_id(),
                        report_id: report_id.clone(),
                        finding_type: "website_overview".into(),
                        statement: summary.clone(),
                        source_url: page.url,
                        excerpt: Some(page.text_content.chars().take(400).collect()),
                        confidence: Some(0.9),
                        evidence_type: EvidenceType::VerifiedObservation.as_str().into(),
                        captured_at: now.clone(),
                    });
                }
                Err(err) => {
                    status = "partial".to_string();
                    summary = format!("Website fetch failed: {err}");
                }
            }
        }

        let report = ResearchReport {
            id: report_id,
            company_id: company.id,
            status,
            summary: Some(summary),
            business_model: None,
            products_json: None,
            technology_json: None,
            growth_signals_json: None,
            pain_points_json: None,
            research_version: 1,
            created_at: now.clone(),
            completed_at: Some(now),
        };
        self.research_repo.save_report(&report).await?;
        for ev in collected_evidence {
            self.research_repo.add_evidence(&ev).await?;
        }
        self.company_repo
            .update_score(company_id, 50.0, "researched")
            .await?;
        Ok(report)
    }

    pub async fn latest_report(&self, company_id: &str) -> DomainResult<Option<ResearchReport>> {
        self.research_repo.latest_report(company_id).await
    }
}

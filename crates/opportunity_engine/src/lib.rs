use ai_engine::validate_opportunity_evidence;
use database::{Database, ResearchRepo};
use domain::{new_id, now_iso, DomainResult, Opportunity, OpportunityAssessment};

pub struct OpportunityService {
    repo: ResearchRepo,
}

impl OpportunityService {
    pub fn new(db: Database) -> Self {
        Self {
            repo: ResearchRepo::new(db),
        }
    }

    /// Saves an opportunity after validating attached evidence (fact vs hypothesis).
    pub async fn record_assessed_opportunity(
        &self,
        company_id: &str,
        service_id: &str,
        title: &str,
        assessment: &mut OpportunityAssessment,
        evidence_ids: &[String],
    ) -> DomainResult<Opportunity> {
        let evidence_score = validate_opportunity_evidence(assessment).unwrap_or(0.0);
        let now = now_iso();
        let opp = Opportunity {
            id: new_id(),
            company_id: company_id.into(),
            service_id: service_id.into(),
            title: title.into(),
            problem_hypothesis: Some(assessment.problem_hypothesis.clone()),
            proposed_solution: Some(assessment.proposed_solution.clone()),
            relevance_score: assessment.confidence,
            evidence_score,
            estimated_value: None,
            status: if assessment.requires_human_review {
                "needs_review".into()
            } else {
                "qualified".into()
            },
            created_at: now.clone(),
            updated_at: now,
        };
        self.repo.save_opportunity(&opp, evidence_ids).await?;
        Ok(opp)
    }

    pub async fn list(&self, limit: i64) -> DomainResult<Vec<Opportunity>> {
        self.repo.list_opportunities(limit).await
    }

    pub async fn approve(&self, id: &str) -> DomainResult<()> {
        self.repo.update_opportunity_status(id, "approved").await
    }
}

use crate::{map_sqlx_err, Database};
use domain::{
    now_iso, DomainResult, Opportunity, ResearchEvidence, ResearchReport,
};
use sqlx::Row;

#[derive(Clone)]
pub struct ResearchRepo {
    db: Database,
}

impl ResearchRepo {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub async fn save_report(&self, report: &ResearchReport) -> DomainResult<()> {
        sqlx::query(
            "INSERT INTO research_reports (
                id, company_id, status, summary, business_model, products_json,
                technology_json, growth_signals_json, pain_points_json,
                research_version, created_at, completed_at
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&report.id)
        .bind(&report.company_id)
        .bind(&report.status)
        .bind(&report.summary)
        .bind(&report.business_model)
        .bind(&report.products_json)
        .bind(&report.technology_json)
        .bind(&report.growth_signals_json)
        .bind(&report.pain_points_json)
        .bind(report.research_version)
        .bind(&report.created_at)
        .bind(&report.completed_at)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn latest_report(&self, company_id: &str) -> DomainResult<Option<ResearchReport>> {
        let row = sqlx::query(
            "SELECT * FROM research_reports WHERE company_id = ? ORDER BY created_at DESC LIMIT 1",
        )
        .bind(company_id)
        .fetch_optional(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(row.map(|r| ResearchReport {
            id: r.get("id"),
            company_id: r.get("company_id"),
            status: r.get("status"),
            summary: r.get("summary"),
            business_model: r.get("business_model"),
            products_json: r.get("products_json"),
            technology_json: r.get("technology_json"),
            growth_signals_json: r.get("growth_signals_json"),
            pain_points_json: r.get("pain_points_json"),
            research_version: r.get("research_version"),
            created_at: r.get("created_at"),
            completed_at: r.get("completed_at"),
        }))
    }

    pub async fn add_evidence(&self, ev: &ResearchEvidence) -> DomainResult<()> {
        sqlx::query(
            "INSERT INTO research_evidence (
                id, report_id, finding_type, statement, source_url, excerpt,
                confidence, evidence_type, captured_at
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&ev.id)
        .bind(&ev.report_id)
        .bind(&ev.finding_type)
        .bind(&ev.statement)
        .bind(&ev.source_url)
        .bind(&ev.excerpt)
        .bind(ev.confidence)
        .bind(&ev.evidence_type)
        .bind(&ev.captured_at)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn has_opportunity_for_company_service(
        &self,
        company_id: &str,
        service_id: &str,
    ) -> DomainResult<bool> {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM opportunities WHERE company_id = ? AND service_id = ?",
        )
        .bind(company_id)
        .bind(service_id)
        .fetch_one(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(count > 0)
    }

    pub async fn save_opportunity(&self, opp: &Opportunity, evidence_ids: &[String]) -> DomainResult<()> {
        sqlx::query(
            "INSERT INTO opportunities (
                id, company_id, service_id, title, problem_hypothesis, proposed_solution,
                relevance_score, evidence_score, estimated_value, status, created_at, updated_at
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&opp.id)
        .bind(&opp.company_id)
        .bind(&opp.service_id)
        .bind(&opp.title)
        .bind(&opp.problem_hypothesis)
        .bind(&opp.proposed_solution)
        .bind(opp.relevance_score)
        .bind(opp.evidence_score)
        .bind(&opp.estimated_value)
        .bind(&opp.status)
        .bind(&opp.created_at)
        .bind(&opp.updated_at)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;

        for eid in evidence_ids {
            sqlx::query(
                "INSERT OR IGNORE INTO opportunity_evidence (opportunity_id, evidence_id) VALUES (?, ?)",
            )
            .bind(&opp.id)
            .bind(eid)
            .execute(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        }
        Ok(())
    }

    pub async fn list_opportunities(&self, limit: i64) -> DomainResult<Vec<Opportunity>> {
        let rows = sqlx::query(
            "SELECT * FROM opportunities ORDER BY relevance_score DESC, updated_at DESC LIMIT ?",
        )
        .bind(limit)
        .fetch_all(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(rows
            .iter()
            .map(|r| Opportunity {
                id: r.get("id"),
                company_id: r.get("company_id"),
                service_id: r.get("service_id"),
                title: r.get("title"),
                problem_hypothesis: r.get("problem_hypothesis"),
                proposed_solution: r.get("proposed_solution"),
                relevance_score: r.get("relevance_score"),
                evidence_score: r.get("evidence_score"),
                estimated_value: r.get("estimated_value"),
                status: r.get("status"),
                created_at: r.get("created_at"),
                updated_at: r.get("updated_at"),
            })
            .collect())
    }

    pub async fn list_evidence_for_report(&self, report_id: &str) -> DomainResult<Vec<ResearchEvidence>> {
        let rows = sqlx::query(
            "SELECT * FROM research_evidence WHERE report_id = ? ORDER BY captured_at DESC",
        )
        .bind(report_id)
        .fetch_all(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(rows
            .iter()
            .map(|r| ResearchEvidence {
                id: r.get("id"),
                report_id: r.get("report_id"),
                finding_type: r.get("finding_type"),
                statement: r.get("statement"),
                source_url: r.get("source_url"),
                excerpt: r.get("excerpt"),
                confidence: r.get("confidence"),
                evidence_type: r.get("evidence_type"),
                captured_at: r.get("captured_at"),
            })
            .collect())
    }

    pub async fn update_opportunity_status(&self, id: &str, status: &str) -> DomainResult<()> {
        sqlx::query("UPDATE opportunities SET status = ?, updated_at = ? WHERE id = ?")
            .bind(status)
            .bind(now_iso())
            .bind(id)
            .execute(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        Ok(())
    }
}

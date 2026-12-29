use crate::{map_sqlx_err, Database};
use domain::{
    new_id, normalize_company_name, normalize_domain, now_iso, Company, DiscoveredCompany,
    DomainError, DomainResult,
};
use sqlx::Row;

#[derive(Clone)]
pub struct CompanyRepo {
    db: Database,
}

impl CompanyRepo {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    /// Inserts a discovered company or merges into the canonical record matching `primary_domain`
    /// or `normalized_name`. Returns `(company_id, inserted_new)`.
    pub async fn upsert_discovered(
        &self,
        input: &DiscoveredCompany,
        source_id: Option<&str>,
    ) -> DomainResult<(Company, bool)> {
        let normalized_name = normalize_company_name(&input.name);
        let primary_domain = input.website.as_deref().and_then(normalize_domain);
        let now = now_iso();

        let existing_id: Option<String> = if let Some(ref dom) = primary_domain {
            sqlx::query_scalar("SELECT id FROM companies WHERE primary_domain = ?")
                .bind(dom)
                .fetch_optional(self.db.pool())
                .await
                .map_err(map_sqlx_err)?
        } else {
            None
        };

        let existing_id = match existing_id {
            Some(id) => Some(id),
            None => sqlx::query_scalar("SELECT id FROM companies WHERE normalized_name = ? LIMIT 1")
                .bind(&normalized_name)
                .fetch_optional(self.db.pool())
                .await
                .map_err(map_sqlx_err)?,
        };

        let (company_id, is_new) = if let Some(id) = existing_id {
            sqlx::query(
                "UPDATE companies
                 SET website = COALESCE(website, ?),
                     primary_domain = COALESCE(primary_domain, ?),
                     description = COALESCE(description, ?),
                     industry = COALESCE(industry, ?),
                     country = COALESCE(country, ?),
                     city = COALESCE(city, ?),
                     employee_range = COALESCE(employee_range, ?),
                     updated_at = ?
                 WHERE id = ?",
            )
            .bind(&input.website)
            .bind(&primary_domain)
            .bind(&input.description)
            .bind(&input.industry)
            .bind(&input.country)
            .bind(&input.city)
            .bind(&input.employee_range)
            .bind(&now)
            .bind(&id)
            .execute(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
            (id, false)
        } else {
            let id = new_id();
            sqlx::query(
                "INSERT INTO companies (
                    id, name, normalized_name, website, primary_domain, description,
                    industry, country, city, employee_range, collection_source,
                    source_status, lead_score, created_at, updated_at
                 ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'discovered', 0, ?, ?)",
            )
            .bind(&id)
            .bind(input.name.trim())
            .bind(&normalized_name)
            .bind(&input.website)
            .bind(&primary_domain)
            .bind(&input.description)
            .bind(&input.industry)
            .bind(&input.country)
            .bind(&input.city)
            .bind(&input.employee_range)
            .bind(&input.source_type)
            .bind(&now)
            .bind(&now)
            .execute(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
            (id, true)
        };

        // Always record source provenance.
        sqlx::query(
            "INSERT INTO company_sources (id, company_id, source_id, source_url, source_type, evidence_json, discovered_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(new_id())
        .bind(&company_id)
        .bind(source_id)
        .bind(&input.source_url)
        .bind(&input.source_type)
        .bind(&input.evidence_json)
        .bind(&now)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;

        let company = self.get(&company_id).await?;
        Ok((company, is_new))
    }

    pub async fn get(&self, id: &str) -> DomainResult<Company> {
        let row = sqlx::query("SELECT * FROM companies WHERE id = ?")
            .bind(id)
            .fetch_optional(self.db.pool())
            .await
            .map_err(map_sqlx_err)?
            .ok_or_else(|| DomainError::NotFound {
                entity: "company".into(),
                id: id.into(),
            })?;
        Ok(row_to_company(&row))
    }

    pub async fn list(&self, limit: i64, offset: i64) -> DomainResult<Vec<Company>> {
        let rows = sqlx::query(
            "SELECT * FROM companies
             ORDER BY lead_score DESC, updated_at DESC
             LIMIT ? OFFSET ?",
        )
        .bind(limit)
        .bind(offset)
        .fetch_all(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(rows.iter().map(row_to_company).collect())
    }

    pub async fn search_fts(&self, query: &str, limit: i64) -> DomainResult<Vec<Company>> {
        let safe = query.trim().replace('"', "");
        if safe.is_empty() {
            return self.list(limit, 0).await;
        }
        let rows = sqlx::query(
            "SELECT c.*
             FROM companies_fts f
             JOIN companies c ON c.id = f.company_id
             WHERE companies_fts MATCH ?
             ORDER BY rank
             LIMIT ?",
        )
        .bind(format!("\"{safe}\"*"))
        .bind(limit)
        .fetch_all(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(rows.iter().map(row_to_company).collect())
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn save_dossier(
        &self,
        id: &str,
        phone: Option<&str>,
        primary_email: Option<&str>,
        business_summary: Option<&str>,
        pain_point: Option<&str>,
        pitch_summary: Option<&str>,
        buyer_reason: Option<&str>,
        lead_score: f64,
        status: &str,
    ) -> DomainResult<()> {
        sqlx::query(
            "UPDATE companies
             SET phone = COALESCE(?, phone),
                 primary_email = COALESCE(?, primary_email),
                 business_summary = COALESCE(?, business_summary),
                 pain_point = COALESCE(?, pain_point),
                 pitch_summary = COALESCE(?, pitch_summary),
                 buyer_reason = COALESCE(?, buyer_reason),
                 lead_score = ?,
                 source_status = ?,
                 updated_at = ?
             WHERE id = ?",
        )
        .bind(phone)
        .bind(primary_email)
        .bind(business_summary)
        .bind(pain_point)
        .bind(pitch_summary)
        .bind(buyer_reason)
        .bind(lead_score)
        .bind(status)
        .bind(now_iso())
        .bind(id)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn update_score(&self, id: &str, score: f64, status: &str) -> DomainResult<()> {
        sqlx::query("UPDATE companies SET lead_score = ?, source_status = ?, updated_at = ? WHERE id = ?")
            .bind(score)
            .bind(status)
            .bind(now_iso())
            .bind(id)
            .execute(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn merge(&self, canonical_id: &str, duplicate_id: &str) -> DomainResult<Company> {
        if canonical_id == duplicate_id {
            return self.get(canonical_id).await;
        }
        let mut tx = self.db.pool().begin().await.map_err(map_sqlx_err)?;
        sqlx::query("UPDATE contacts SET company_id = ? WHERE company_id = ?")
            .bind(canonical_id)
            .bind(duplicate_id)
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx_err)?;
        sqlx::query("UPDATE opportunities SET company_id = ? WHERE company_id = ?")
            .bind(canonical_id)
            .bind(duplicate_id)
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx_err)?;
        sqlx::query("UPDATE research_reports SET company_id = ? WHERE company_id = ?")
            .bind(canonical_id)
            .bind(duplicate_id)
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx_err)?;
        sqlx::query("UPDATE company_sources SET company_id = ? WHERE company_id = ?")
            .bind(canonical_id)
            .bind(duplicate_id)
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx_err)?;
        sqlx::query("DELETE FROM companies WHERE id = ?")
            .bind(duplicate_id)
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx_err)?;
        tx.commit().await.map_err(map_sqlx_err)?;
        self.get(canonical_id).await
    }
}

fn row_to_company(r: &sqlx::sqlite::SqliteRow) -> Company {
    Company {
        id: r.get("id"),
        name: r.get("name"),
        normalized_name: r.get("normalized_name"),
        website: r.get("website"),
        primary_domain: r.get("primary_domain"),
        description: r.get("description"),
        industry: r.get("industry"),
        country: r.get("country"),
        city: r.get("city"),
        employee_range: r.get("employee_range"),
        company_type: r.get("company_type"),
        linkedin_url: r.get("linkedin_url"),
        phone: r.get("phone"),
        primary_email: r.get("primary_email"),
        collection_source: r.get("collection_source"),
        business_summary: r.get("business_summary"),
        pain_point: r.get("pain_point"),
        pitch_summary: r.get("pitch_summary"),
        buyer_reason: r.get("buyer_reason"),
        source_status: r.get("source_status"),
        lead_score: r.get("lead_score"),
        created_at: r.get("created_at"),
        updated_at: r.get("updated_at"),
    }
}

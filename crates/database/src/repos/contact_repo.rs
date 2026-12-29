use crate::{map_sqlx_err, Database};
use domain::{new_id, now_iso, Contact, DomainError, DomainResult, EmailVerificationRecord};
use sqlx::Row;

#[derive(Clone)]
pub struct ContactRepo {
    db: Database,
}

impl ContactRepo {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub async fn create(&self, contact: &Contact) -> DomainResult<Contact> {
        sqlx::query(
            "INSERT INTO contacts (
                id, company_id, first_name, last_name, full_name, job_title, seniority,
                email, email_status, phone, linkedin_url, country, created_at, updated_at
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&contact.id)
        .bind(&contact.company_id)
        .bind(&contact.first_name)
        .bind(&contact.last_name)
        .bind(&contact.full_name)
        .bind(&contact.job_title)
        .bind(&contact.seniority)
        .bind(&contact.email)
        .bind(&contact.email_status)
        .bind(&contact.phone)
        .bind(&contact.linkedin_url)
        .bind(&contact.country)
        .bind(&contact.created_at)
        .bind(&contact.updated_at)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        self.get(&contact.id).await
    }

    pub async fn get(&self, id: &str) -> DomainResult<Contact> {
        let row = sqlx::query("SELECT * FROM contacts WHERE id = ?")
            .bind(id)
            .fetch_optional(self.db.pool())
            .await
            .map_err(map_sqlx_err)?
            .ok_or_else(|| DomainError::NotFound {
                entity: "contact".into(),
                id: id.into(),
            })?;
        Ok(row_to_contact(&row))
    }

    pub async fn list(&self, company_id: Option<&str>, limit: i64) -> DomainResult<Vec<Contact>> {
        let rows = if let Some(cid) = company_id {
            sqlx::query(
                "SELECT * FROM contacts WHERE company_id = ? ORDER BY updated_at DESC LIMIT ?",
            )
            .bind(cid)
            .bind(limit)
            .fetch_all(self.db.pool())
            .await
            .map_err(map_sqlx_err)?
        } else {
            sqlx::query("SELECT * FROM contacts ORDER BY updated_at DESC LIMIT ?")
                .bind(limit)
                .fetch_all(self.db.pool())
                .await
                .map_err(map_sqlx_err)?
        };
        Ok(rows.iter().map(row_to_contact).collect())
    }

    pub async fn record_verification(
        &self,
        contact_id: &str,
        email: &str,
        status: &str,
        provider: &str,
        details_json: Option<String>,
    ) -> DomainResult<EmailVerificationRecord> {
        let id = new_id();
        let now = now_iso();
        sqlx::query(
            "INSERT INTO email_verifications (id, contact_id, email, status, provider, checked_at, details_json)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&id)
        .bind(contact_id)
        .bind(email)
        .bind(status)
        .bind(provider)
        .bind(&now)
        .bind(&details_json)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        sqlx::query("UPDATE contacts SET email = ?, email_status = ?, updated_at = ? WHERE id = ?")
            .bind(email)
            .bind(status)
            .bind(&now)
            .bind(contact_id)
            .execute(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        Ok(EmailVerificationRecord {
            id,
            contact_id: contact_id.into(),
            email: email.into(),
            status: status.into(),
            provider: Some(provider.into()),
            checked_at: now,
            details_json,
        })
    }
}

fn row_to_contact(r: &sqlx::sqlite::SqliteRow) -> Contact {
    Contact {
        id: r.get("id"),
        company_id: r.get("company_id"),
        first_name: r.get("first_name"),
        last_name: r.get("last_name"),
        full_name: r.get("full_name"),
        job_title: r.get("job_title"),
        seniority: r.get("seniority"),
        email: r.get("email"),
        email_status: r.get("email_status"),
        phone: r.get("phone"),
        linkedin_url: r.get("linkedin_url"),
        country: r.get("country"),
        created_at: r.get("created_at"),
        updated_at: r.get("updated_at"),
    }
}

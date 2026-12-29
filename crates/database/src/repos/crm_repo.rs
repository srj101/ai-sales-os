use crate::{map_sqlx_err, Database};
use domain::{Asset, Deal, DomainError, DomainResult, Note, Task};
use sqlx::Row;

#[derive(Clone)]
pub struct CrmRepo {
    db: Database,
}

impl CrmRepo {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub async fn create_deal(&self, deal: &Deal) -> DomainResult<Deal> {
        sqlx::query(
            "INSERT INTO deals (id, company_id, contact_id, opportunity_id, title, stage, value_usd, probability, expected_close_date, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&deal.id)
        .bind(&deal.company_id)
        .bind(&deal.contact_id)
        .bind(&deal.opportunity_id)
        .bind(&deal.title)
        .bind(&deal.stage)
        .bind(deal.value_usd)
        .bind(deal.probability)
        .bind(&deal.expected_close_date)
        .bind(&deal.created_at)
        .bind(&deal.updated_at)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        self.get_deal(&deal.id).await
    }

    pub async fn get_deal(&self, id: &str) -> DomainResult<Deal> {
        let r = sqlx::query("SELECT * FROM deals WHERE id = ?")
            .bind(id)
            .fetch_optional(self.db.pool())
            .await
            .map_err(map_sqlx_err)?
            .ok_or_else(|| DomainError::NotFound {
                entity: "deal".into(),
                id: id.into(),
            })?;
        Ok(Deal {
            id: r.get("id"),
            company_id: r.get("company_id"),
            contact_id: r.get("contact_id"),
            opportunity_id: r.get("opportunity_id"),
            title: r.get("title"),
            stage: r.get("stage"),
            value_usd: r.get("value_usd"),
            probability: r.get("probability"),
            expected_close_date: r.get("expected_close_date"),
            created_at: r.get("created_at"),
            updated_at: r.get("updated_at"),
        })
    }

    pub async fn list_deals(&self) -> DomainResult<Vec<Deal>> {
        let rows = sqlx::query("SELECT * FROM deals ORDER BY updated_at DESC")
            .fetch_all(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        Ok(rows
            .iter()
            .map(|r| Deal {
                id: r.get("id"),
                company_id: r.get("company_id"),
                contact_id: r.get("contact_id"),
                opportunity_id: r.get("opportunity_id"),
                title: r.get("title"),
                stage: r.get("stage"),
                value_usd: r.get("value_usd"),
                probability: r.get("probability"),
                expected_close_date: r.get("expected_close_date"),
                created_at: r.get("created_at"),
                updated_at: r.get("updated_at"),
            })
            .collect())
    }

    pub async fn update_deal_stage(&self, id: &str, stage: &str, updated_at: &str) -> DomainResult<()> {
        sqlx::query("UPDATE deals SET stage = ?, updated_at = ? WHERE id = ?")
            .bind(stage)
            .bind(updated_at)
            .bind(id)
            .execute(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn create_task(&self, task: &Task) -> DomainResult<()> {
        sqlx::query(
            "INSERT INTO tasks (id, title, description, entity_type, entity_id, due_at, status, priority, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&task.id)
        .bind(&task.title)
        .bind(&task.description)
        .bind(&task.entity_type)
        .bind(&task.entity_id)
        .bind(&task.due_at)
        .bind(&task.status)
        .bind(task.priority)
        .bind(&task.created_at)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn list_tasks(&self) -> DomainResult<Vec<Task>> {
        let rows = sqlx::query("SELECT * FROM tasks ORDER BY priority ASC, created_at DESC")
            .fetch_all(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        Ok(rows
            .iter()
            .map(|r| Task {
                id: r.get("id"),
                title: r.get("title"),
                description: r.get("description"),
                entity_type: r.get("entity_type"),
                entity_id: r.get("entity_id"),
                due_at: r.get("due_at"),
                status: r.get("status"),
                priority: r.get("priority"),
                created_at: r.get("created_at"),
            })
            .collect())
    }

    pub async fn list_notes(&self, entity_type: &str, entity_id: &str) -> DomainResult<Vec<Note>> {
        let rows = sqlx::query(
            "SELECT * FROM notes WHERE entity_type = ? AND entity_id = ? ORDER BY created_at DESC",
        )
        .bind(entity_type)
        .bind(entity_id)
        .fetch_all(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(rows
            .iter()
            .map(|r| Note {
                id: r.get("id"),
                entity_type: r.get("entity_type"),
                entity_id: r.get("entity_id"),
                content: r.get("content"),
                created_at: r.get("created_at"),
            })
            .collect())
    }

    pub async fn complete_task(&self, id: &str) -> DomainResult<()> {
        sqlx::query("UPDATE tasks SET status = 'completed' WHERE id = ?")
            .bind(id)
            .execute(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn add_note(&self, note: &Note) -> DomainResult<()> {
        sqlx::query(
            "INSERT INTO notes (id, entity_type, entity_id, content, created_at) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(&note.id)
        .bind(&note.entity_type)
        .bind(&note.entity_id)
        .bind(&note.content)
        .bind(&note.created_at)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn save_asset(&self, asset: &Asset) -> DomainResult<()> {
        sqlx::query(
            "INSERT INTO assets (id, category_id, name, asset_type, file_path, external_url, thumbnail_path, mime_type, size_bytes, sha256, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&asset.id)
        .bind(&asset.category_id)
        .bind(&asset.name)
        .bind(&asset.asset_type)
        .bind(&asset.file_path)
        .bind(&asset.external_url)
        .bind(&asset.thumbnail_path)
        .bind(&asset.mime_type)
        .bind(asset.size_bytes)
        .bind(&asset.sha256)
        .bind(&asset.created_at)
        .execute(self.db.pool())
        .await
        .map_err(map_sqlx_err)?;
        Ok(())
    }

    pub async fn list_assets(&self) -> DomainResult<Vec<Asset>> {
        let rows = sqlx::query("SELECT * FROM assets ORDER BY created_at DESC")
            .fetch_all(self.db.pool())
            .await
            .map_err(map_sqlx_err)?;
        Ok(rows
            .iter()
            .map(|r| Asset {
                id: r.get("id"),
                category_id: r.get("category_id"),
                name: r.get("name"),
                asset_type: r.get("asset_type"),
                file_path: r.get("file_path"),
                external_url: r.get("external_url"),
                thumbnail_path: r.get("thumbnail_path"),
                mime_type: r.get("mime_type"),
                size_bytes: r.get("size_bytes"),
                sha256: r.get("sha256"),
                created_at: r.get("created_at"),
            })
            .collect())
    }
}

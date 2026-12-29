use domain::{DomainError, DomainResult};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use sqlx::{Pool, Sqlite};
use std::path::Path;
use std::str::FromStr;
use std::time::Duration;

#[derive(Clone)]
pub struct Database {
    pool: Pool<Sqlite>,
}

impl Database {
    /// Opens a file-backed SQLite database optimized for a 16 GB local Mac mini (WAL mode, FKs, FTS5).
    pub async fn open_path(path: impl AsRef<Path>) -> DomainResult<Self> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| DomainError::Storage(format!("failed creating db dir: {e}")))?;
        }
        let url = format!("sqlite://{}", path.display());
        Self::open_url(&url, 8).await
    }

    /// Opens an isolated in-memory SQLite database (single connection so schema persists across calls).
    pub async fn open_in_memory() -> DomainResult<Self> {
        Self::open_url("sqlite::memory:", 1).await
    }

    async fn open_url(url: &str, max_connections: u32) -> DomainResult<Self> {
        let is_memory = url.contains(":memory:");
        let mut opts = SqliteConnectOptions::from_str(url)
            .map_err(|e| DomainError::Storage(format!("invalid sqlite url: {e}")))?
            .create_if_missing(true)
            .foreign_keys(true)
            .busy_timeout(Duration::from_millis(5000));

        if !is_memory {
            opts = opts
                .journal_mode(SqliteJournalMode::Wal)
                .synchronous(SqliteSynchronous::Normal);
        }

        let pool = SqlitePoolOptions::new()
            .max_connections(max_connections)
            .connect_with(opts)
            .await
            .map_err(|e| DomainError::Storage(format!("sqlite connect failed: {e}")))?;

        sqlx::query("PRAGMA temp_store = MEMORY;")
            .execute(&pool)
            .await
            .map_err(|e| DomainError::Storage(e.to_string()))?;
        sqlx::query("PRAGMA cache_size = -32000;")
            .execute(&pool)
            .await
            .map_err(|e| DomainError::Storage(e.to_string()))?;
        if !is_memory {
            sqlx::query("PRAGMA mmap_size = 268435456;")
                .execute(&pool)
                .await
                .map_err(|e| DomainError::Storage(e.to_string()))?;
        }

        let db = Self { pool };
        db.migrate().await?;
        Ok(db)
    }

    pub async fn migrate(&self) -> DomainResult<()> {
        sqlx::migrate!("../../migrations")
            .run(&self.pool)
            .await
            .map_err(|e| DomainError::Storage(format!("migration failed: {e}")))
    }

    pub fn pool(&self) -> &Pool<Sqlite> {
        &self.pool
    }

    pub async fn is_wal_mode(&self) -> DomainResult<bool> {
        let mode: String = sqlx::query_scalar("PRAGMA journal_mode;")
            .fetch_one(&self.pool)
            .await
            .map_err(|e| DomainError::Storage(e.to_string()))?;
        Ok(mode.eq_ignore_ascii_case("wal"))
    }

    pub async fn backup_to(&self, dest: impl AsRef<Path>) -> DomainResult<()> {
        let dest = dest.as_ref();
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| DomainError::Storage(format!("backup dir error: {e}")))?;
        }
        let escaped = dest.to_string_lossy().replace('\'', "''");
        let stmt = format!("VACUUM INTO '{escaped}';");
        sqlx::query(&stmt)
            .execute(&self.pool)
            .await
            .map_err(|e| DomainError::Storage(format!("backup failed: {e}")))?;
        if !dest.exists() {
            return Err(DomainError::Storage(format!(
                "backup command completed without creating '{}' (in-memory databases require file-backed SQLite)",
                dest.display()
            )));
        }
        Ok(())
    }

    pub async fn checkpoint_and_close(&self) {
        let _ = sqlx::query("PRAGMA wal_checkpoint(TRUNCATE);")
            .execute(&self.pool)
            .await;
        self.pool.close().await;
    }

    pub async fn log_audit(
        &self,
        action: &str,
        entity_type: Option<&str>,
        entity_id: Option<&str>,
        details: Option<serde_json::Value>,
    ) -> DomainResult<()> {
        let id = domain::new_id();
        let now = domain::now_iso();
        let details_json = details.map(|v| v.to_string());
        sqlx::query(
            "INSERT INTO audit_logs (id, action, entity_type, entity_id, details_json, created_at)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(id)
        .bind(action)
        .bind(entity_type)
        .bind(entity_id)
        .bind(details_json)
        .bind(now)
        .execute(&self.pool)
        .await
        .map_err(|e| DomainError::Storage(e.to_string()))?;
        Ok(())
    }
}

pub fn map_sqlx_err(err: sqlx::Error) -> DomainError {
    DomainError::Storage(err.to_string())
}

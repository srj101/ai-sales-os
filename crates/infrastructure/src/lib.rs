pub mod memory;

pub use memory::*;

use domain::{DomainError, DomainResult, WorkerConfig};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Local filesystem layout matching the macOS Application Support convention:
/// `~/Library/Application Support/AISalesOS/...`
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub root: PathBuf,
    pub database_file: PathBuf,
    pub backups_dir: PathBuf,
    pub attachments_dir: PathBuf,
    pub images_dir: PathBuf,
    pub videos_dir: PathBuf,
    pub thumbnails_dir: PathBuf,
    pub documents_dir: PathBuf,
    pub demos_dir: PathBuf,
    pub research_dir: PathBuf,
    pub exports_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub config_dir: PathBuf,
}

impl AppPaths {
    pub fn from_root(root: PathBuf) -> Self {
        let db_dir = root.join("database");
        let assets_dir = root.join("assets");
        Self {
            database_file: db_dir.join("sales-os.sqlite"),
            backups_dir: db_dir.join("backups"),
            attachments_dir: assets_dir.join("attachments"),
            images_dir: assets_dir.join("images"),
            videos_dir: assets_dir.join("videos"),
            thumbnails_dir: assets_dir.join("thumbnails"),
            documents_dir: assets_dir.join("documents"),
            demos_dir: assets_dir.join("demos"),
            research_dir: root.join("research"),
            exports_dir: root.join("exports"),
            logs_dir: root.join("logs"),
            cache_dir: root.join("cache"),
            config_dir: root.join("config"),
            root,
        }
    }

    pub fn macos_default() -> DomainResult<Self> {
        let base = directories::BaseDirs::new()
            .ok_or_else(|| DomainError::Storage("unable to resolve macOS Application Support dir".into()))?;
        Ok(Self::from_root(base.data_dir().join("AISalesOS")))
    }

    pub fn ensure_dirs(&self) -> DomainResult<()> {
        for dir in [
            &self.backups_dir,
            &self.attachments_dir,
            &self.images_dir,
            &self.videos_dir,
            &self.thumbnails_dir,
            &self.documents_dir,
            &self.demos_dir,
            &self.research_dir,
            &self.exports_dir,
            &self.logs_dir,
            &self.cache_dir,
            &self.config_dir,
        ] {
            std::fs::create_dir_all(dir)
                .map_err(|e| DomainError::Storage(format!("failed creating {}: {e}", dir.display())))?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub workers: WorkerConfig,
    pub local_ai_enabled: bool,
    pub memory_budget_gb: f64,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            workers: WorkerConfig::default(),
            local_ai_enabled: false, // Optional local inference, off by default
            memory_budget_gb: 16.0,
        }
    }
}

impl AppConfig {
    pub fn load_or_default(config_file: &Path) -> Self {
        let Ok(raw) = std::fs::read_to_string(config_file) else {
            return Self::default();
        };
        toml::from_str(&raw).unwrap_or_default()
    }
}

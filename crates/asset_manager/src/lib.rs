use database::{CrmRepo, Database};
use domain::{new_id, now_iso, Asset, DomainResult};
use security::{validate_attachment, DEFAULT_MAX_ATTACHMENT_BYTES};
use sha2::{Digest, Sha256};

pub struct AssetManagerService {
    repo: CrmRepo,
    max_attachment_bytes: u64,
}

impl AssetManagerService {
    pub fn new(db: Database) -> Self {
        Self {
            repo: CrmRepo::new(db),
            max_attachment_bytes: DEFAULT_MAX_ATTACHMENT_BYTES,
        }
    }

    pub async fn register_file_asset(
        &self,
        name: String,
        filename: &str,
        bytes: &[u8],
        storage_path: String,
    ) -> DomainResult<Asset> {
        let mime = validate_attachment(filename, bytes.len() as u64, self.max_attachment_bytes)?;
        let digest = hex::encode(Sha256::digest(bytes));
        let asset = Asset {
            id: new_id(),
            category_id: None,
            name,
            asset_type: "file".into(),
            file_path: Some(storage_path),
            external_url: None,
            thumbnail_path: None,
            mime_type: Some(mime),
            size_bytes: Some(bytes.len() as i64),
            sha256: Some(digest),
            created_at: now_iso(),
        };
        self.repo.save_asset(&asset).await?;
        Ok(asset)
    }

    pub async fn register_video_link(
        &self,
        name: String,
        external_url: String,
        thumbnail_path: Option<String>,
    ) -> DomainResult<Asset> {
        let asset = Asset {
            id: new_id(),
            category_id: None,
            name,
            asset_type: "video_link".into(),
            file_path: None,
            external_url: Some(external_url),
            thumbnail_path,
            mime_type: Some("text/html".into()),
            size_bytes: None,
            sha256: None,
            created_at: now_iso(),
        };
        self.repo.save_asset(&asset).await?;
        Ok(asset)
    }

    pub async fn list_assets(&self) -> DomainResult<Vec<Asset>> {
        self.repo.list_assets().await
    }
}

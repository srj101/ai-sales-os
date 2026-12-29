use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Asset {
    pub id: String,
    pub category_id: Option<String>,
    pub name: String,
    pub asset_type: String,
    pub file_path: Option<String>,
    pub external_url: Option<String>,
    pub thumbnail_path: Option<String>,
    pub mime_type: Option<String>,
    pub size_bytes: Option<i64>,
    pub sha256: Option<String>,
    pub created_at: String,
}

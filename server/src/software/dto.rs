use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

#[derive(Debug, FromRow)]
pub struct SoftwareRow {
    pub id: i32,
    pub software_key: String,
    pub name: String,
    pub description: Option<String>,
    pub deploy_path: Option<String>,
    pub deploy_mode: String,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
    pub server_ids: Vec<i32>,
    pub version_count: i64,
    pub latest_version: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct SoftwareResponse {
    pub id: i32,
    pub software_key: String,
    pub name: String,
    pub description: Option<String>,
    pub deploy_path: Option<String>,
    pub deploy_mode: String,
    pub server_ids: Vec<i32>,
    pub server_count: usize,
    pub version_count: i64,
    pub latest_version: Option<String>,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

impl From<SoftwareRow> for SoftwareResponse {
    fn from(row: SoftwareRow) -> Self {
        let server_count = row.server_ids.len();
        Self {
            id: row.id,
            software_key: row.software_key,
            name: row.name,
            description: row.description,
            deploy_path: row.deploy_path,
            deploy_mode: row.deploy_mode,
            server_ids: row.server_ids,
            server_count,
            version_count: row.version_count,
            latest_version: row.latest_version,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct SoftwareRequest {
    pub software_key: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub deploy_path: String,
    pub deploy_mode: String,
    pub server_ids: Vec<i32>,
}

use chrono::NaiveDateTime;
use serde::Serialize;
use sqlx::FromRow;

#[derive(Debug, Clone, FromRow)]
pub struct SoftwareVersionRow {
    pub id: i32,
    pub software_id: i32,
    pub version: String,
    #[allow(dead_code)]
    pub sort_key: i32,
    pub notes: Option<String>,
    pub artifact_storage: String,
    pub artifact_key: String,
    pub artifact_name: String,
    pub artifact_size: i64,
    pub artifact_sha256: String,
    pub artifact_ext: Option<String>,
    pub artifact_type: String,
    pub post_script: Option<String>,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

#[derive(Debug, Serialize)]
pub struct SoftwareVersionResponse {
    pub id: i32,
    pub software_id: i32,
    pub version: String,
    pub notes: Option<String>,
    pub artifact_name: String,
    pub artifact_size: i64,
    pub artifact_sha256: String,
    pub artifact_ext: Option<String>,
    pub artifact_type: String,
    pub post_script: Option<String>,
    pub artifact_storage: String,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

impl From<SoftwareVersionRow> for SoftwareVersionResponse {
    fn from(row: SoftwareVersionRow) -> Self {
        Self {
            id: row.id,
            software_id: row.software_id,
            version: row.version,
            notes: row.notes,
            artifact_name: row.artifact_name,
            artifact_size: row.artifact_size,
            artifact_sha256: row.artifact_sha256,
            artifact_ext: row.artifact_ext,
            artifact_type: row.artifact_type,
            post_script: row.post_script,
            artifact_storage: row.artifact_storage,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

#[derive(Debug)]
pub struct NewVersion {
    pub version: String,
    pub sort_key: i32,
    pub notes: Option<String>,
    pub artifact_storage: String,
    pub artifact_key: String,
    pub artifact_name: String,
    pub artifact_size: i64,
    pub artifact_sha256: String,
    pub artifact_ext: Option<String>,
    pub artifact_type: String,
    pub post_script: Option<String>,
}

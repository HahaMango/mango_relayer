use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

use crate::versions::dto::SoftwareVersionRow;

#[derive(Debug, FromRow)]
pub struct ReleaseRow {
    pub id: i32,
    #[allow(dead_code)]
    pub batch_id: Uuid,
    pub software_id: i32,
    pub version_id: i32,
    pub server_id: i32,
    pub trigger: String,
    pub status: String,
    pub software_name: String,
    pub deploy_path: String,
    pub server_name: String,
    pub host: String,
    pub port: i32,
    pub login_user: String,
    pub current_step: Option<String>,
    pub uploaded_bytes: i64,
    pub total_bytes: i64,
    pub completed_files: i32,
    pub total_files: i32,
    pub error_message: Option<String>,
    pub log_tail: Option<String>,
    pub created_at: NaiveDateTime,
    pub started_at: Option<NaiveDateTime>,
    pub finished_at: Option<NaiveDateTime>,
}

#[derive(Debug, FromRow)]
pub struct BatchSummaryRow {
    pub batch_id: Uuid,
    pub software_id: i32,
    pub software_name: String,
    pub version_id: i32,
    pub version: String,
    pub trigger: String,
    pub created_at: NaiveDateTime,
    pub total: i64,
    pub success_count: i64,
    pub failed_count: i64,
    pub active_count: i64,
    pub server_names: Vec<String>,
    pub error_messages: Vec<String>,
}

pub struct NewRelease<'a> {
    pub batch_id: Uuid,
    pub software_id: i32,
    pub version_id: i32,
    pub server_id: i32,
    pub trigger: &'a str,
    pub software_name: &'a str,
    pub deploy_path: &'a str,
    pub server_name: &'a str,
    pub host: &'a str,
    pub port: i32,
    pub login_user: &'a str,
    pub created_at: NaiveDateTime,
}

pub fn aggregate_status(total: i64, success: i64, failed: i64, active: i64) -> &'static str {
    if active > 0 {
        "running"
    } else if success == total {
        "success"
    } else if failed == total {
        "failed"
    } else {
        "partial"
    }
}

#[derive(Debug, Deserialize)]
pub struct CreateReleaseRequest {
    pub server_ids: Vec<i32>,
}

#[derive(Debug, Deserialize)]
pub struct ReleaseListQuery {
    pub software_id: Option<i32>,
    pub version_id: Option<i32>,
    pub status: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ReleaseBatchSummary {
    pub batch_id: Uuid,
    pub status: &'static str,
    pub trigger: String,
    pub software_id: i32,
    pub software_name: String,
    pub version_id: i32,
    pub version: String,
    pub server_count: i64,
    pub success_count: i64,
    pub failed_count: i64,
    pub active_count: i64,
    pub server_names: Vec<String>,
    pub error_messages: Vec<String>,
    pub created_at: NaiveDateTime,
}

impl From<BatchSummaryRow> for ReleaseBatchSummary {
    fn from(row: BatchSummaryRow) -> Self {
        Self {
            batch_id: row.batch_id,
            status: aggregate_status(row.total, row.success_count, row.failed_count, row.active_count),
            trigger: row.trigger,
            software_id: row.software_id,
            software_name: row.software_name,
            version_id: row.version_id,
            version: row.version,
            server_count: row.total,
            success_count: row.success_count,
            failed_count: row.failed_count,
            active_count: row.active_count,
            server_names: row.server_names,
            error_messages: row.error_messages,
            created_at: row.created_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ReleaseRecordResponse {
    pub id: i32,
    pub server_id: i32,
    pub server_name: String,
    pub host: String,
    pub port: i32,
    pub login_user: String,
    pub deploy_path: String,
    pub status: String,
    pub current_step: Option<String>,
    pub uploaded_bytes: i64,
    pub total_bytes: i64,
    pub completed_files: i32,
    pub total_files: i32,
    pub error_message: Option<String>,
    pub log_tail: Option<String>,
    pub created_at: NaiveDateTime,
    pub started_at: Option<NaiveDateTime>,
    pub finished_at: Option<NaiveDateTime>,
}

impl From<ReleaseRow> for ReleaseRecordResponse {
    fn from(row: ReleaseRow) -> Self {
        Self {
            id: row.id,
            server_id: row.server_id,
            server_name: row.server_name,
            host: row.host,
            port: row.port,
            login_user: row.login_user,
            deploy_path: row.deploy_path,
            status: row.status,
            current_step: row.current_step,
            uploaded_bytes: row.uploaded_bytes,
            total_bytes: row.total_bytes,
            completed_files: row.completed_files,
            total_files: row.total_files,
            error_message: row.error_message,
            log_tail: row.log_tail,
            created_at: row.created_at,
            started_at: row.started_at,
            finished_at: row.finished_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ReleaseBatchDetail {
    pub batch_id: Uuid,
    pub status: &'static str,
    pub trigger: String,
    pub software_id: i32,
    pub software_name: String,
    pub version_id: i32,
    pub version: String,
    pub artifact_name: Option<String>,
    pub artifact_size: Option<i64>,
    pub artifact_sha256: Option<String>,
    pub artifact_type: Option<String>,
    pub post_script: Option<String>,
    pub created_at: NaiveDateTime,
    pub records: Vec<ReleaseRecordResponse>,
}

impl ReleaseBatchDetail {
    pub fn new(batch_id: Uuid, version: SoftwareVersionRow, rows: Vec<ReleaseRow>) -> Option<Self> {
        let first = rows.first()?;
        let total = rows.len() as i64;
        let success = rows.iter().filter(|row| row.status == "success").count() as i64;
        let failed = rows.iter().filter(|row| row.status == "failed").count() as i64;
        let active = rows
            .iter()
            .filter(|row| matches!(row.status.as_str(), "pending" | "running"))
            .count() as i64;

        Some(Self {
            batch_id,
            status: aggregate_status(total, success, failed, active),
            trigger: first.trigger.clone(),
            software_id: first.software_id,
            software_name: first.software_name.clone(),
            version_id: version.id,
            version: version.version,
            artifact_name: version.artifact_name,
            artifact_size: version.artifact_size,
            artifact_sha256: version.artifact_sha256,
            artifact_type: version.artifact_type,
            post_script: version.post_script,
            created_at: first.created_at,
            records: rows.into_iter().map(ReleaseRecordResponse::from).collect(),
        })
    }
}

pub struct RowSnapshot<'a> {
    pub step: &'a str,
    pub uploaded_bytes: i64,
    pub total_bytes: i64,
    pub completed_files: i32,
    pub total_files: i32,
    pub log_tail: &'a str,
}

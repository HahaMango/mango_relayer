use std::{collections::BTreeSet, path::Path, sync::Arc};

use futures_util::{stream, StreamExt};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::{
    archive::{EntryKind, ExtractLimits},
    error::AppError,
    limits::RELEASE_CONCURRENCY,
    software::{dto::SoftwareRow, repository as software_repository},
    servers::repository as servers_repository,
    state::AppState,
    versions::{dto::SoftwareVersionRow, repository as versions_repository},
};

use super::{
    dto::{CreateReleaseRequest, NewRelease, ReleaseBatchDetail, ReleaseBatchSummary, ReleaseListQuery, ReleaseRow},
    executor::{self, PlannedFile, ReleasePlan},
    repository,
};

pub async fn create_manual(
    state: &AppState,
    software_id: i32,
    version_id: i32,
    payload: CreateReleaseRequest,
) -> Result<ReleaseBatchDetail, AppError> {
    let mut server_ids = payload.server_ids;
    server_ids.sort_unstable();
    server_ids.dedup();
    if server_ids.is_empty() {
        return Err(AppError::Validation("server_ids must not be empty".to_owned()));
    }

    let mut tx = state.db.begin().await?;
    let software = software_repository::find_software(&mut tx, software_id)
        .await?
        .ok_or_else(|| AppError::NotFound("software not found".to_owned()))?;
    versions_repository::find_version(&mut tx, software_id, version_id)
        .await?
        .ok_or_else(|| AppError::NotFound("version not found".to_owned()))?;
    if !server_ids.iter().all(|id| software.server_ids.contains(id)) {
        return Err(AppError::Validation(
            "server_ids must all belong to the software's associated servers".to_owned(),
        ));
    }

    let batch_id = insert_batch(&mut tx, "manual", &software, version_id, &server_ids).await?;
    tx.commit().await?;

    tokio::spawn(run_batch(state.clone(), batch_id));
    load_detail(state, batch_id).await
}

pub async fn trigger_auto(state: &AppState, software_id: i32, version_id: i32) {
    if let Err(error) = try_trigger_auto(state, software_id, version_id).await {
        tracing::error!(%error, software_id, version_id, "failed to start automatic release");
    }
}

async fn try_trigger_auto(
    state: &AppState,
    software_id: i32,
    version_id: i32,
) -> Result<(), AppError> {
    let mut tx = state.db.begin().await?;
    let Some(software) = software_repository::find_software(&mut tx, software_id).await? else {
        return Ok(());
    };
    if software.deploy_mode != "auto" || software.server_ids.is_empty() {
        return Ok(());
    }

    let batch_id = insert_batch(&mut tx, "auto", &software, version_id, &software.server_ids).await?;
    tx.commit().await?;

    tokio::spawn(run_batch(state.clone(), batch_id));
    Ok(())
}

pub async fn list_batches(
    state: &AppState,
    query: ReleaseListQuery,
) -> Result<Vec<ReleaseBatchSummary>, AppError> {
    let mut conn = state.db.acquire().await?;
    let rows = repository::list_batches(&mut conn, query.software_id, query.version_id).await?;
    Ok(rows
        .into_iter()
        .map(ReleaseBatchSummary::from)
        .filter(|summary| {
            query
                .status
                .as_deref()
                .map_or(true, |status| summary.status == status)
        })
        .collect())
}

pub async fn get_batch(state: &AppState, batch_id: Uuid) -> Result<ReleaseBatchDetail, AppError> {
    load_detail(state, batch_id).await
}

pub async fn recover_interrupted(pool: &PgPool, artifact_dir: &Path) -> Result<(), sqlx::Error> {
    let interrupted = repository::mark_interrupted(pool).await?;
    if interrupted > 0 {
        tracing::warn!(interrupted, "marked interrupted release records as failed");
    }
    let _ = tokio::fs::remove_dir_all(artifact_dir.join(".release-work")).await;
    Ok(())
}

async fn insert_batch(
    conn: &mut PgConnection,
    trigger: &str,
    software: &SoftwareRow,
    version_id: i32,
    server_ids: &[i32],
) -> Result<Uuid, AppError> {
    let batch_id = Uuid::new_v4();
    let created_at = repository::now_local();
    let deploy_path = software.deploy_path.as_deref().unwrap_or("");

    for server_id in server_ids {
        let server = servers_repository::find_server(conn, *server_id)
            .await?
            .ok_or_else(|| AppError::Validation("one or more server_ids do not exist".to_owned()))?;
        let record = NewRelease {
            batch_id,
            software_id: software.id,
            version_id,
            server_id: *server_id,
            trigger,
            software_name: &software.name,
            deploy_path,
            server_name: &server.name,
            host: &server.host,
            port: server.port,
            login_user: &server.login_user,
            created_at,
        };
        if !repository::insert_pending(conn, &record).await? {
            repository::insert_failed(conn, &record, "该服务器已有进行中的发布").await?;
        }
    }

    Ok(batch_id)
}

async fn load_detail(state: &AppState, batch_id: Uuid) -> Result<ReleaseBatchDetail, AppError> {
    let mut conn = state.db.acquire().await?;
    let rows = repository::batch_rows(&mut conn, batch_id).await?;
    let first = rows
        .first()
        .ok_or_else(|| AppError::NotFound("release batch not found".to_owned()))?;
    let version = versions_repository::find_version_by_id(&mut conn, first.version_id)
        .await?
        .ok_or_else(|| AppError::NotFound("version not found".to_owned()))?;
    ReleaseBatchDetail::new(batch_id, version, rows)
        .ok_or_else(|| AppError::NotFound("release batch not found".to_owned()))
}

async fn run_batch(state: AppState, batch_id: Uuid) {
    if let Err(error) = execute_batch(&state, batch_id).await {
        tracing::error!(%error, %batch_id, "release batch failed");
        let _ = repository::fail_unfinished(&state.db, batch_id, "发布任务异常中断").await;
    }
}

async fn execute_batch(state: &AppState, batch_id: Uuid) -> Result<(), AppError> {
    let rows: Vec<ReleaseRow> = {
        let mut conn = state.db.acquire().await?;
        repository::list_pending(&mut conn, batch_id).await?
    };
    let Some(first) = rows.first() else {
        return Ok(());
    };

    let version = {
        let mut conn = state.db.acquire().await?;
        versions_repository::find_version(&mut conn, first.software_id, first.version_id).await?
    };
    let work_dir = state
        .config
        .artifact_dir
        .join(".release-work")
        .join(batch_id.to_string());

    let plan = match version {
        Some(version) => build_plan(state, &version, &work_dir).await,
        None => Err("版本不存在".to_owned()),
    };
    let plan = match plan {
        Ok(plan) => Arc::new(plan),
        Err(message) => {
            repository::fail_unfinished(&state.db, batch_id, &message).await?;
            let _ = tokio::fs::remove_dir_all(&work_dir).await;
            return Ok(());
        }
    };

    repository::mark_batch_running(&state.db, batch_id).await?;
    stream::iter(rows)
        .for_each_concurrent(RELEASE_CONCURRENCY, |row| {
            executor::run_row(state.clone(), row, Arc::clone(&plan))
        })
        .await;

    let _ = tokio::fs::remove_dir_all(&work_dir).await;
    Ok(())
}

async fn build_plan(
    state: &AppState,
    version: &SoftwareVersionRow,
    work_dir: &Path,
) -> Result<ReleasePlan, String> {
    let mut dirs = BTreeSet::new();
    let mut files = Vec::new();
    let has_artifact = if let Some(key) = version.artifact_key.as_deref() {
        let storage = version
            .artifact_storage
            .as_deref()
            .ok_or_else(|| "产物存储后端不可用".to_owned())?;
        let backend = state
            .storage
            .get(storage)
            .map_err(|_| "产物存储后端不可用".to_owned())?;
        let stored = backend
            .local_path(key)
            .ok_or_else(|| "产物存储后端不支持本地读取".to_owned())?;
        let artifact_type = version.artifact_type.as_deref().unwrap_or("other");
        if artifact_type == "archive" {
            let extractor = state
                .archives
                .get(version.artifact_ext.as_deref())
                .map_err(|error| format!("归档解压失败: {error}"))?;
            let dest = work_dir.to_path_buf();
            let limits = ExtractLimits::default();
            let tree = tokio::task::spawn_blocking(move || extractor.extract(&stored, &dest, &limits))
                .await
                .map_err(|error| format!("归档解压失败: {error}"))?
                .map_err(|error| format!("归档解压失败: {error}"))?;

            for entry in tree.entries {
                match entry.kind {
                    EntryKind::Directory => {
                        executor::add_ancestor_dirs(&mut dirs, &entry.path, true)
                    }
                    EntryKind::File => {
                        executor::add_ancestor_dirs(&mut dirs, &entry.path, false);
                        files.push(PlannedFile {
                            local: work_dir.join(&entry.path),
                            remote: entry.path,
                            mode: entry.mode,
                            size: entry.size,
                            sha256: entry.sha256,
                        });
                    }
                }
            }
        } else {
            let artifact_name = version
                .artifact_name
                .as_deref()
                .ok_or_else(|| "产物信息不完整".to_owned())?;
            let artifact_size = version
                .artifact_size
                .ok_or_else(|| "产物信息不完整".to_owned())?;
            let artifact_sha256 = version
                .artifact_sha256
                .as_deref()
                .ok_or_else(|| "产物信息不完整".to_owned())?;
            let mode = if artifact_type == "binary" { 0o755 } else { 0o644 };
            files.push(PlannedFile {
                local: stored,
                remote: artifact_name.to_owned(),
                mode,
                size: artifact_size as u64,
                sha256: artifact_sha256.to_owned(),
            });
        }
        true
    } else {
        false
    };

    if !has_artifact && version.post_script.is_none() {
        return Err("版本既没有构建产物也没有后置脚本".to_owned());
    }

    Ok(ReleasePlan::new(
        dirs,
        files,
        version.post_script.clone(),
        has_artifact,
    ))
}

use std::sync::{Arc, Mutex};

use axum::extract::multipart::{Field, Multipart, MultipartError};
use futures_util::{future, StreamExt, TryStreamExt};
use uuid::Uuid;

use crate::{
    archive::ExtractLimits,
    error::AppError,
    releases,
    software::repository as software_repository,
    state::AppState,
    storage::{ArtifactStream, StorageError},
};

use super::{
    artifact::classify_artifact,
    dto::{LatestVersionScriptResponse, NewVersion, SoftwareVersionResponse},
    repository,
};

pub const MAX_ARTIFACT_SIZE: u64 = 1024 * 1024 * 1024;
const MAX_VERSION_LENGTH: usize = 64;
const MAX_NOTES_LENGTH: usize = 1024;
const MAX_METADATA_FIELD_BYTES: usize = 16 * 1024;
const MAX_POST_SCRIPT_BYTES: usize = 64 * 1024;
const SNIFF_PREFIX_BYTES: usize = 512;

pub struct ArtifactDownload {
    pub name: String,
    pub size: i64,
    pub stream: ArtifactStream<'static>,
}

pub async fn list(
    state: &AppState,
    software_id: i32,
) -> Result<Vec<SoftwareVersionResponse>, AppError> {
    let mut conn = state.db.acquire().await?;
    ensure_software_exists(&mut conn, software_id).await?;
    let rows = repository::list_versions(&mut conn, software_id).await?;
    Ok(rows
        .into_iter()
        .map(SoftwareVersionResponse::from)
        .collect())
}

pub async fn latest_script(
    state: &AppState,
    software_id: i32,
) -> Result<LatestVersionScriptResponse, AppError> {
    let mut conn = state.db.acquire().await?;
    ensure_software_exists(&mut conn, software_id).await?;
    let latest = repository::find_latest_version_script(&mut conn, software_id).await?;
    Ok(match latest {
        Some((version, post_script)) => LatestVersionScriptResponse {
            version: Some(version),
            post_script,
        },
        None => LatestVersionScriptResponse {
            version: None,
            post_script: None,
        },
    })
}

pub async fn get(
    state: &AppState,
    software_id: i32,
    version_id: i32,
) -> Result<SoftwareVersionResponse, AppError> {
    let mut conn = state.db.acquire().await?;
    let row = repository::find_version(&mut conn, software_id, version_id)
        .await?
        .ok_or_else(version_not_found)?;
    Ok(row.into())
}

pub async fn create(
    state: &AppState,
    software_id: i32,
    multipart: Multipart,
) -> Result<SoftwareVersionResponse, AppError> {
    {
        let mut conn = state.db.acquire().await?;
        ensure_software_exists(&mut conn, software_id).await?;
    }

    let mut uploaded: Option<(String, String)> = None;
    let result = async {
        let prepared = parse_and_store(state, software_id, multipart, &mut uploaded).await?;
        validate_archive(state, &prepared).await?;
        persist(state, software_id, prepared).await
    }
    .await;

    match result {
        Ok(response) => {
            releases::service::trigger_auto(state, software_id, response.id).await;
            Ok(response)
        }
        Err(error) => {
            if let Some((kind, key)) = uploaded {
                delete_artifact_quietly(state, &kind, &key).await;
            }
            Err(error)
        }
    }
}

pub async fn delete(state: &AppState, software_id: i32, version_id: i32) -> Result<(), AppError> {
    let mut tx = state.db.begin().await?;
    if releases::repository::has_release_records(&mut tx, version_id).await? {
        return Err(AppError::Conflict(
            "version has release records and cannot be deleted".to_owned(),
        ));
    }
    let row = repository::delete_version(&mut tx, software_id, version_id)
        .await?
        .ok_or_else(version_not_found)?;
    tx.commit().await?;

    if let (Some(storage), Some(key)) = (
        row.artifact_storage.as_deref(),
        row.artifact_key.as_deref(),
    ) {
        if let Err(error) = delete_artifact(state, storage, key).await {
            tracing::warn!(
                %error,
                software_id,
                version_id,
                backend = %storage,
                "failed to delete version artifact after deleting record"
            );
        }
    }

    Ok(())
}

pub async fn open_artifact(
    state: &AppState,
    software_id: i32,
    version_id: i32,
) -> Result<ArtifactDownload, AppError> {
    let mut conn = state.db.acquire().await?;
    let row = repository::find_version(&mut conn, software_id, version_id)
        .await?
        .ok_or_else(version_not_found)?;

    let Some(storage) = row.artifact_storage.as_deref() else {
        return Err(artifact_not_found());
    };
    let Some(key) = row.artifact_key.as_deref() else {
        return Err(artifact_not_found());
    };
    let Some(name) = row.artifact_name else {
        return Err(artifact_not_found());
    };
    let Some(size) = row.artifact_size else {
        return Err(artifact_not_found());
    };

    let backend = state
        .storage
        .get(storage)
        .map_err(map_storage_error)?;
    let stream = backend.open(key).await.map_err(map_storage_error)?;

    Ok(ArtifactDownload { name, size, stream })
}

async fn ensure_software_exists(
    conn: &mut sqlx::PgConnection,
    software_id: i32,
) -> Result<(), AppError> {
    if software_repository::find_software(conn, software_id)
        .await?
        .is_none()
    {
        return Err(AppError::NotFound("software not found".to_owned()));
    }
    Ok(())
}

async fn validate_archive(state: &AppState, fields: &NewVersion) -> Result<(), AppError> {
    if fields.artifact_type.as_deref() != Some("archive") {
        return Ok(());
    }
    let storage = fields
        .artifact_storage
        .as_deref()
        .ok_or_else(|| AppError::Validation("artifact storage is missing".to_owned()))?;
    let key = fields
        .artifact_key
        .as_deref()
        .ok_or_else(|| AppError::Validation("artifact key is missing".to_owned()))?;

    let extractor = state
        .archives
        .get(fields.artifact_ext.as_deref())
        .map_err(|error| AppError::Validation(error.to_string()))?;
    let backend = state
        .storage
        .get(storage)
        .map_err(map_storage_error)?;
    let archive = backend
        .local_path(key)
        .ok_or_else(|| AppError::Internal("artifact storage backend is not available".to_owned()))?;

    let scratch = state
        .config
        .artifact_dir
        .join(format!(".validate-{}", Uuid::new_v4()));
    let dest = scratch.clone();
    let limits = ExtractLimits::default();
    let result = tokio::task::spawn_blocking(move || extractor.extract(&archive, &dest, &limits))
        .await
        .map_err(|error| AppError::Internal(format!("archive validation failed: {error}")))?;
    let _ = tokio::fs::remove_dir_all(&scratch).await;

    result
        .map(|_| ())
        .map_err(|error| AppError::Validation(format!("invalid archive: {error}")))
}

async fn persist(
    state: &AppState,
    software_id: i32,
    fields: NewVersion,
) -> Result<SoftwareVersionResponse, AppError> {
    let mut tx = state.db.begin().await?;
    if software_repository::find_software(&mut tx, software_id)
        .await?
        .is_none()
    {
        return Err(AppError::NotFound("software not found".to_owned()));
    }

    let row = repository::insert_version(&mut tx, software_id, &fields, repository::now_local())
        .await
        .map_err(map_insert_error)?;

    tx.commit().await?;
    Ok(row.into())
}

struct UploadedFileInfo {
    storage: String,
    key: String,
    name: String,
    size: u64,
    sha256: String,
    ext: Option<String>,
    kind: &'static str,
}

async fn parse_and_store(
    state: &AppState,
    software_id: i32,
    mut multipart: Multipart,
    uploaded: &mut Option<(String, String)>,
) -> Result<NewVersion, AppError> {
    let mut version_raw: Option<String> = None;
    let mut notes_raw: Option<String> = None;
    let mut post_script_raw: Option<String> = None;
    let mut file_info: Option<UploadedFileInfo> = None;

    while let Some(field) = multipart.next_field().await.map_err(multipart_error)? {
        let Some(name) = field.name().map(str::to_owned) else {
            drain_field(field).await?;
            continue;
        };

        match name.as_str() {
            "version" => {
                if version_raw.is_some() {
                    return Err(AppError::Validation(
                        "version field must appear only once".to_owned(),
                    ));
                }
                let value = read_text_field(field, "version").await?;
                validate_version(&value)?;
                version_raw = Some(value);
            }
            "notes" => {
                if notes_raw.is_some() {
                    return Err(AppError::Validation(
                        "notes field must appear only once".to_owned(),
                    ));
                }
                let value = read_text_field(field, "notes").await?;
                validate_notes(&value)?;
                notes_raw = Some(value);
            }
            "post_script" => {
                if post_script_raw.is_some() {
                    return Err(AppError::Validation(
                        "post_script field must appear only once".to_owned(),
                    ));
                }
                post_script_raw = Some(
                    read_text_field_with_limit(field, "post_script", MAX_POST_SCRIPT_BYTES).await?,
                );
            }
            "file" => {
                if file_info.is_some() {
                    return Err(AppError::Validation(
                        "file field must appear only once".to_owned(),
                    ));
                }
                let raw_name = field.file_name().ok_or_else(|| {
                    AppError::Validation("file field must include a filename".to_owned())
                })?;
                let artifact_name = normalize_artifact_name(raw_name)?;
                let backend = state.storage.default_backend().map_err(map_storage_error)?;
                let kind = backend.kind().to_owned();
                let key = format!("software/{software_id}/{}", Uuid::new_v4());
                let prefix = Arc::new(Mutex::new(Vec::with_capacity(SNIFF_PREFIX_BYTES)));
                let stream = limited_upload_stream(field, Arc::clone(&prefix));
                let stored = backend.put(&key, stream).await.map_err(map_storage_error)?;
                let prefix_bytes = prefix
                    .lock()
                    .map(|buffer| buffer.clone())
                    .unwrap_or_default();
                let (artifact_ext, artifact_type) =
                    classify_artifact(&artifact_name, &prefix_bytes);

                *uploaded = Some((kind.clone(), key.clone()));
                file_info = Some(UploadedFileInfo {
                    storage: kind,
                    key,
                    name: artifact_name,
                    size: stored.size,
                    sha256: stored.sha256,
                    ext: artifact_ext,
                    kind: artifact_type,
                });
            }
            _ => drain_field(field).await?,
        }
    }

    let version_raw =
        version_raw.ok_or_else(|| AppError::Validation("version is required".to_owned()))?;
    let (version, sort_key) = validate_version(&version_raw)?;
    let notes = match notes_raw {
        Some(raw) => validate_notes(&raw)?,
        None => None,
    };
    let post_script = match post_script_raw {
        Some(raw) => validate_post_script(&raw)?,
        None => None,
    };
    if file_info.is_none() && post_script.is_none() {
        return Err(AppError::Validation(
            "artifact or post_script is required".to_owned(),
        ));
    }
    let artifact = match file_info {
        Some(file) => {
            let artifact_size = i64::try_from(file.size)
                .map_err(|_| AppError::PayloadTooLarge("artifact size is out of range".to_owned()))?;
            (
                Some(file.storage),
                Some(file.key),
                Some(file.name),
                Some(artifact_size),
                Some(file.sha256),
                file.ext,
                Some(file.kind.to_owned()),
            )
        }
        None => (None, None, None, None, None, None, None),
    };
    let (
        artifact_storage,
        artifact_key,
        artifact_name,
        artifact_size,
        artifact_sha256,
        artifact_ext,
        artifact_type,
    ) = artifact;

    Ok(NewVersion {
        version,
        sort_key,
        notes,
        artifact_storage,
        artifact_key,
        artifact_name,
        artifact_size,
        artifact_sha256,
        artifact_ext,
        artifact_type,
        post_script,
    })
}

fn limited_upload_stream<'a>(
    field: Field<'a>,
    prefix: Arc<Mutex<Vec<u8>>>,
) -> ArtifactStream<'a> {
    let limited = field
        .map_err(|error| {
            StorageError::InvalidInput(format!("invalid multipart upload: {}", error.body_text()))
        })
        .scan(0u64, move |total, result| {
            let item = match result {
                Ok(chunk) => {
                    *total = total.saturating_add(chunk.len() as u64);
                    if *total > MAX_ARTIFACT_SIZE {
                        Some(Err(StorageError::TooLarge))
                    } else {
                        if let Ok(mut buffer) = prefix.lock() {
                            if buffer.len() < SNIFF_PREFIX_BYTES {
                                let remaining = SNIFF_PREFIX_BYTES - buffer.len();
                                let take = remaining.min(chunk.len());
                                buffer.extend_from_slice(&chunk[..take]);
                            }
                        }
                        Some(Ok(chunk))
                    }
                }
                Err(error) => Some(Err(error)),
            };
            future::ready(item)
        });
    Box::pin(limited)
}

async fn read_text_field(field: Field<'_>, name: &str) -> Result<String, AppError> {
    read_text_field_with_limit(field, name, MAX_METADATA_FIELD_BYTES).await
}

async fn read_text_field_with_limit(
    mut field: Field<'_>,
    name: &str,
    limit: usize,
) -> Result<String, AppError> {
    let mut bytes = Vec::new();
    while let Some(chunk) = field.chunk().await.map_err(multipart_error)? {
        if bytes.len().saturating_add(chunk.len()) > limit {
            return Err(AppError::Validation(format!("{name} is too large")));
        }
        bytes.extend_from_slice(&chunk);
    }
    String::from_utf8(bytes)
        .map_err(|_| AppError::Validation(format!("{name} must be valid UTF-8")))
}

async fn drain_field(mut field: Field<'_>) -> Result<(), AppError> {
    while field.chunk().await.map_err(multipart_error)?.is_some() {}
    Ok(())
}

fn multipart_error(error: MultipartError) -> AppError {
    AppError::Validation(format!("invalid multipart form: {}", error.body_text()))
}

fn validate_version(value: &str) -> Result<(String, i32), AppError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation("version must not be empty".to_owned()));
    }
    if trimmed.chars().count() > MAX_VERSION_LENGTH {
        return Err(AppError::Validation(format!(
            "version must be at most {MAX_VERSION_LENGTH} characters"
        )));
    }

    let mut parts = trimmed.split('.');
    let major = parse_version_segment(parts.next())?;
    let minor = parse_version_segment(parts.next())?;
    let patch = parse_version_segment(parts.next())?;
    if parts.next().is_some() {
        return Err(invalid_version());
    }

    let sort_key = major * 1_000_000 + minor * 1_000 + patch;
    Ok((trimmed.to_owned(), sort_key))
}

fn parse_version_segment(segment: Option<&str>) -> Result<i32, AppError> {
    let segment = segment.ok_or_else(invalid_version)?;
    if segment.is_empty() || segment.len() > 3 {
        return Err(invalid_version());
    }
    if !segment.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(invalid_version());
    }
    if segment.len() > 1 && segment.starts_with('0') {
        return Err(invalid_version());
    }
    let value: i32 = segment.parse().map_err(|_| invalid_version())?;
    if value > 999 {
        return Err(invalid_version());
    }
    Ok(value)
}

fn invalid_version() -> AppError {
    AppError::Validation(
        "version must match x.x.x with segments from 0 to 999 and no leading zeros".to_owned(),
    )
}

fn validate_notes(value: &str) -> Result<Option<String>, AppError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.chars().count() > MAX_NOTES_LENGTH {
        return Err(AppError::Validation(format!(
            "notes must be at most {MAX_NOTES_LENGTH} characters"
        )));
    }
    Ok(Some(trimmed.to_owned()))
}

fn validate_post_script(value: &str) -> Result<Option<String>, AppError> {
    if value.trim().is_empty() {
        return Ok(None);
    }
    if value.len() > MAX_POST_SCRIPT_BYTES {
        return Err(AppError::Validation(format!(
            "post_script must be at most {MAX_POST_SCRIPT_BYTES} bytes"
        )));
    }
    Ok(Some(value.to_owned()))
}

fn normalize_artifact_name(raw: &str) -> Result<String, AppError> {
    let name = raw.rsplit(['/', '\\']).next().unwrap_or(raw).trim();
    if name.is_empty() {
        return Err(AppError::Validation(
            "artifact filename must not be empty".to_owned(),
        ));
    }
    if name.chars().any(char::is_control) {
        return Err(AppError::Validation(
            "artifact filename must not contain control characters".to_owned(),
        ));
    }
    if name.chars().count() > 255 {
        return Err(AppError::Validation(
            "artifact filename must be at most 255 characters".to_owned(),
        ));
    }
    Ok(name.to_owned())
}

async fn delete_artifact_quietly(state: &AppState, kind: &str, key: &str) {
    if let Err(error) = delete_artifact(state, kind, key).await {
        tracing::warn!(%error, backend = %kind, "failed to delete artifact during compensation");
    }
}

async fn delete_artifact(state: &AppState, kind: &str, key: &str) -> Result<(), StorageError> {
    let backend = state.storage.get(kind)?;
    backend.delete(key).await
}

fn map_insert_error(error: sqlx::Error) -> AppError {
    if let sqlx::Error::Database(database_error) = &error {
        match database_error.code().as_deref() {
            Some("23505") => return AppError::Conflict("version already exists".to_owned()),
            Some("23514") | Some("22001") => {
                return AppError::Validation("invalid version data".to_owned())
            }
            _ => {}
        }
    }
    AppError::from(error)
}

fn map_storage_error(error: StorageError) -> AppError {
    match error {
        StorageError::TooLarge => {
            AppError::PayloadTooLarge("artifact must be at most 1 GiB".to_owned())
        }
        StorageError::NotFound => AppError::NotFound("artifact not found".to_owned()),
        StorageError::InvalidKey => AppError::Internal("invalid artifact storage key".to_owned()),
        StorageError::InvalidInput(message) => AppError::Validation(message),
        StorageError::UnknownBackend(kind) => {
            tracing::error!(backend = %kind, "unknown artifact storage backend");
            AppError::Internal("artifact storage backend is not available".to_owned())
        }
        StorageError::Io(message) => {
            tracing::error!(error = %message, "artifact storage error");
            AppError::Internal("artifact storage error".to_owned())
        }
    }
}

fn version_not_found() -> AppError {
    AppError::NotFound("version not found".to_owned())
}

fn artifact_not_found() -> AppError {
    AppError::NotFound("artifact not found".to_owned())
}

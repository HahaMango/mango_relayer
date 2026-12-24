use crate::{
    error::AppError,
    servers::repository as servers_repository,
    state::AppState,
};

use super::{
    dto::{SoftwareRequest, SoftwareResponse},
    repository,
};

pub async fn list(state: &AppState) -> Result<Vec<SoftwareResponse>, AppError> {
    let mut conn = state.db.acquire().await?;
    let rows = repository::list_softwares(&mut conn).await?;
    Ok(rows.into_iter().map(SoftwareResponse::from).collect())
}

pub async fn get(state: &AppState, id: i32) -> Result<SoftwareResponse, AppError> {
    let mut conn = state.db.acquire().await?;
    let row = repository::find_software(&mut conn, id)
        .await?
        .ok_or_else(|| AppError::NotFound("software not found".to_owned()))?;
    Ok(row.into())
}

pub async fn create(
    state: &AppState,
    payload: SoftwareRequest,
) -> Result<SoftwareResponse, AppError> {
    let validated = validate(&payload)?;

    let mut tx = state.db.begin().await?;
    ensure_servers_exist(&mut tx, &validated.server_ids).await?;

    let id = repository::insert_software(
        &mut tx,
        &validated.software_key,
        &validated.name,
        validated.description.as_deref(),
        validated.deploy_path.as_deref(),
        &payload.deploy_mode,
    )
    .await
    .map_err(map_write_error)?;

    repository::replace_software_servers(&mut tx, id, &validated.server_ids)
        .await
        .map_err(map_write_error)?;

    let row = repository::find_software(&mut tx, id)
        .await?
        .ok_or_else(|| AppError::Internal("created software could not be loaded".to_owned()))?;

    tx.commit().await?;
    Ok(row.into())
}

pub async fn update(
    state: &AppState,
    id: i32,
    payload: SoftwareRequest,
) -> Result<SoftwareResponse, AppError> {
    let validated = validate(&payload)?;

    let mut tx = state.db.begin().await?;
    let existing = repository::find_software(&mut tx, id).await?;
    if existing.is_none() {
        return Err(AppError::NotFound("software not found".to_owned()));
    }

    ensure_servers_exist(&mut tx, &validated.server_ids).await?;

    let updated = repository::update_software(
        &mut tx,
        id,
        Some(validated.software_key.as_str()),
        Some(validated.name.as_str()),
        Some(validated.description.as_deref()),
        Some(validated.deploy_path.as_deref()),
        Some(payload.deploy_mode.as_str()),
    )
    .await
    .map_err(map_write_error)?;

    if !updated {
        return Err(AppError::NotFound("software not found".to_owned()));
    }

    repository::replace_software_servers(&mut tx, id, &validated.server_ids)
        .await
        .map_err(map_write_error)?;

    let row = repository::find_software(&mut tx, id)
        .await?
        .ok_or_else(|| AppError::Internal("updated software could not be loaded".to_owned()))?;

    tx.commit().await?;
    Ok(row.into())
}

struct ValidatedSoftware {
    software_key: String,
    name: String,
    description: Option<String>,
    deploy_path: Option<String>,
    server_ids: Vec<i32>,
}

fn validate(payload: &SoftwareRequest) -> Result<ValidatedSoftware, AppError> {
    validate_deploy_mode(&payload.deploy_mode)?;
    let deploy_path = validate_optional_text("deploy_path", &payload.deploy_path, 1024)?;
    if deploy_path.as_deref().is_some_and(|path| !path.starts_with('/')) {
        return Err(AppError::Validation(
            "deploy_path must be an absolute path starting with '/'".to_owned(),
        ));
    }
    Ok(ValidatedSoftware {
        software_key: validate_required_text("software_key", &payload.software_key, 100)?,
        name: validate_required_text("name", &payload.name, 200)?,
        description: validate_optional_text("description", &payload.description, 512)?,
        deploy_path,
        server_ids: normalize_server_ids(&payload.server_ids)?,
    })
}

fn validate_required_text(field: &str, value: &str, max_len: usize) -> Result<String, AppError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation(format!("{field} must not be empty")));
    }
    if trimmed.chars().count() > max_len {
        return Err(AppError::Validation(format!(
            "{field} must be at most {max_len} characters"
        )));
    }
    Ok(trimmed.to_owned())
}

fn validate_optional_text(
    field: &str,
    value: &str,
    max_len: usize,
) -> Result<Option<String>, AppError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.chars().count() > max_len {
        return Err(AppError::Validation(format!(
            "{field} must be at most {max_len} characters"
        )));
    }
    Ok(Some(trimmed.to_owned()))
}

fn validate_deploy_mode(value: &str) -> Result<(), AppError> {
    matches!(value, "auto" | "manual")
        .then_some(())
        .ok_or_else(|| AppError::Validation("deploy_mode must be 'auto' or 'manual'".to_owned()))
}

fn normalize_server_ids(server_ids: &[i32]) -> Result<Vec<i32>, AppError> {
    let mut normalized = server_ids.to_vec();
    normalized.sort_unstable();
    normalized.dedup();
    Ok(normalized)
}

async fn ensure_servers_exist(
    conn: &mut sqlx::PgConnection,
    server_ids: &[i32],
) -> Result<(), AppError> {
    let existing = servers_repository::find_existing_server_ids(conn, server_ids).await?;
    if existing.len() != server_ids.len() {
        return Err(AppError::Validation(
            "one or more server_ids do not exist".to_owned(),
        ));
    }
    Ok(())
}

fn map_write_error(error: sqlx::Error) -> AppError {
    if let sqlx::Error::Database(database_error) = &error {
        match database_error.code().as_deref() {
            Some("23505") => {
                return AppError::Conflict("software_key already exists".to_owned())
            }
            Some("23514") | Some("22001") => {
                return AppError::Validation("invalid software data".to_owned())
            }
            _ => {}
        }
    }
    AppError::from(error)
}

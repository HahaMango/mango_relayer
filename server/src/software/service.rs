use crate::{
    error::AppError,
    servers::repository as servers_repository,
    state::AppState,
};

use super::{
    dto::{CreateSoftwareRequest, SoftwareResponse, UpdateSoftwareRequest},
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
    payload: CreateSoftwareRequest,
) -> Result<SoftwareResponse, AppError> {
    let software_key = validate_required_text("software_key", &payload.software_key, 100)?;
    let name = validate_required_text("name", &payload.name, 200)?;
    let description = validate_optional_text("description", &payload.description, 512)?;
    let deploy_path = validate_optional_text("deploy_path", &payload.deploy_path, 1024)?;
    validate_deploy_mode(&payload.deploy_mode)?;
    let server_ids = normalize_server_ids(&payload.server_ids)?;

    let mut tx = state.db.begin().await?;
    ensure_servers_exist(&mut tx, &server_ids).await?;

    let id = repository::insert_software(
        &mut tx,
        &software_key,
        &name,
        description.as_deref(),
        deploy_path.as_deref(),
        &payload.deploy_mode,
    )
    .await
    .map_err(map_write_error)?;

    repository::replace_software_servers(&mut tx, id, &server_ids)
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
    payload: UpdateSoftwareRequest,
) -> Result<SoftwareResponse, AppError> {
    let software_key = match payload.software_key.as_deref() {
        Some(value) => Some(validate_required_text("software_key", value, 100)?),
        None => None,
    };
    let name = match payload.name.as_deref() {
        Some(value) => Some(validate_required_text("name", value, 200)?),
        None => None,
    };
    let description = match payload.description.as_deref() {
        Some(value) => Some(validate_optional_text("description", value, usize::MAX)?),
        None => None,
    };
    let deploy_path = match payload.deploy_path.as_deref() {
        Some(value) => Some(validate_optional_text("deploy_path", value, 1024)?),
        None => None,
    };
    let deploy_mode = match payload.deploy_mode.as_deref() {
        Some(value) => {
            validate_deploy_mode(value)?;
            Some(value)
        }
        None => None,
    };
    let server_ids = match payload.server_ids.as_deref() {
        Some(value) => Some(normalize_server_ids(value)?),
        None => None,
    };

    let mut tx = state.db.begin().await?;
    let existing = repository::find_software(&mut tx, id).await?;
    if existing.is_none() {
        return Err(AppError::NotFound("software not found".to_owned()));
    }

    if let Some(server_ids) = &server_ids {
        ensure_servers_exist(&mut tx, server_ids).await?;
    }

    let updated = repository::update_software(
        &mut tx,
        id,
        software_key.as_deref(),
        name.as_deref(),
        description.as_ref().map(|value| value.as_deref()),
        deploy_path.as_ref().map(|value| value.as_deref()),
        deploy_mode,
    )
    .await
    .map_err(map_write_error)?;

    if !updated {
        return Err(AppError::NotFound("software not found".to_owned()));
    }

    if let Some(server_ids) = &server_ids {
        repository::replace_software_servers(&mut tx, id, server_ids)
            .await
            .map_err(map_write_error)?;
    }

    let row = repository::find_software(&mut tx, id)
        .await?
        .ok_or_else(|| AppError::Internal("updated software could not be loaded".to_owned()))?;

    tx.commit().await?;
    Ok(row.into())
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

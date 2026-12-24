use crate::{
    error::AppError,
    state::AppState,
};

use super::{
    credential::{self, CredentialPayload},
    dto::{ServerFields, ServerRequest, ServerResponse},
    repository,
};

pub async fn list(state: &AppState) -> Result<Vec<ServerResponse>, AppError> {
    let mut conn = state.db.acquire().await?;
    let rows = repository::list_servers(&mut conn).await?;
    Ok(rows.into_iter().map(ServerResponse::from).collect())
}

pub async fn get(state: &AppState, id: i32) -> Result<ServerResponse, AppError> {
    let mut conn = state.db.acquire().await?;
    let row = repository::find_server(&mut conn, id)
        .await?
        .ok_or_else(server_not_found)?;
    Ok(row.into())
}

pub async fn create(state: &AppState, payload: ServerRequest) -> Result<ServerResponse, AppError> {
    let fields = validate_fields(&payload)?;
    let credential = credential_from_request(&fields.auth_type, &payload)?.ok_or_else(|| {
        AppError::Validation(format!(
            "credential is required for auth_type '{}'",
            fields.auth_type
        ))
    })?;

    let mut tx = state.db.begin().await?;
    let now = repository::now_local();
    let id = repository::insert_server(&mut tx, &fields, now).await?;
    let sealed = credential::seal(&state.config.credential_key, id, &fields.auth_type, &credential)?;
    repository::update_server_credential(&mut tx, id, &sealed, now).await?;

    let row = repository::find_server(&mut tx, id)
        .await?
        .ok_or_else(|| AppError::Internal("created server could not be loaded".to_owned()))?;

    tx.commit().await?;
    Ok(row.into())
}

pub async fn update(
    state: &AppState,
    id: i32,
    payload: ServerRequest,
) -> Result<ServerResponse, AppError> {
    let fields = validate_fields(&payload)?;
    let credential = credential_from_request(&fields.auth_type, &payload)?;

    let mut tx = state.db.begin().await?;
    let existing = repository::find_server(&mut tx, id)
        .await?
        .ok_or_else(server_not_found)?;

    if existing.auth_type != fields.auth_type && credential.is_none() {
        return Err(AppError::Validation(format!(
            "credential is required when auth_type changes to '{}'",
            fields.auth_type
        )));
    }

    let now = repository::now_local();
    let updated = repository::update_server_metadata(&mut tx, id, &fields, now).await?;
    if !updated {
        return Err(server_not_found());
    }

    if let Some(credential) = credential {
        let sealed = credential::seal(&state.config.credential_key, id, &fields.auth_type, &credential)?;
        repository::update_server_credential(&mut tx, id, &sealed, now).await?;
    }

    let row = repository::find_server(&mut tx, id)
        .await?
        .ok_or_else(|| AppError::Internal("updated server could not be loaded".to_owned()))?;

    tx.commit().await?;
    Ok(row.into())
}

pub async fn reset_host_key(state: &AppState, id: i32) -> Result<ServerResponse, AppError> {
    let mut tx = state.db.begin().await?;
    if !repository::clear_host_key(&mut tx, id).await? {
        return Err(server_not_found());
    }
    let row = repository::find_server(&mut tx, id)
        .await?
        .ok_or_else(server_not_found)?;
    tx.commit().await?;
    Ok(row.into())
}

pub async fn delete(state: &AppState, id: i32) -> Result<(), AppError> {
    let mut tx = state.db.begin().await?;
    repository::find_server(&mut tx, id)
        .await?
        .ok_or_else(server_not_found)?;

    if repository::is_referenced_by_software(&mut tx, id).await? {
        return Err(AppError::Conflict(
            "server is still referenced by software".to_owned(),
        ));
    }

    repository::delete_server(&mut tx, id).await?;
    tx.commit().await?;
    Ok(())
}

fn server_not_found() -> AppError {
    AppError::NotFound("server not found".to_owned())
}

fn validate_fields(payload: &ServerRequest) -> Result<ServerFields, AppError> {
    let name = validate_required_text("name", &payload.name, 200)?;
    let host = validate_required_text("host", &payload.host, 255)?;
    let login_user = validate_required_text("login_user", &payload.login_user, 100)?;
    let environment = validate_required_text("environment", &payload.environment, 32)?;
    if !(1..=65535).contains(&payload.port) {
        return Err(AppError::Validation(
            "port must be between 1 and 65535".to_owned(),
        ));
    }
    let auth_type = payload.auth_type.trim().to_owned();
    if !matches!(auth_type.as_str(), "key" | "password") {
        return Err(AppError::Validation(
            "auth_type must be 'key' or 'password'".to_owned(),
        ));
    }

    Ok(ServerFields {
        name,
        host,
        port: payload.port,
        login_user,
        environment,
        auth_type,
    })
}

fn credential_from_request(
    auth_type: &str,
    payload: &ServerRequest,
) -> Result<Option<CredentialPayload>, AppError> {
    let password = non_empty(&payload.password);
    let private_key = non_empty(&payload.private_key);
    let passphrase = non_empty(&payload.passphrase);

    match auth_type {
        "password" => {
            if private_key.is_some() || passphrase.is_some() {
                return Err(AppError::Validation(
                    "password auth must not include private_key or passphrase".to_owned(),
                ));
            }
            Ok(password.map(|password| CredentialPayload::Password { password }))
        }
        _ => {
            if password.is_some() {
                return Err(AppError::Validation(
                    "key auth must not include password".to_owned(),
                ));
            }
            match (private_key, passphrase) {
                (None, None) => Ok(None),
                (None, Some(_)) => Err(AppError::Validation(
                    "private_key is required when passphrase is provided".to_owned(),
                )),
                (Some(private_key), passphrase) => Ok(Some(CredentialPayload::Key {
                    private_key,
                    passphrase,
                })),
            }
        }
    }
}

fn non_empty(value: &Option<String>) -> Option<String> {
    value.as_ref().filter(|value| !value.is_empty()).cloned()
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

use axum::{extract::State, Json};
use serde::{Deserialize, Serialize};

use crate::{error::AppError, state::AppState};

use super::service::{issue_token, verify_credentials, TOKEN_TTL_SECONDS};

#[derive(Deserialize)]
pub struct LoginRequest {
    username: String,
    password: String,
}

#[derive(Serialize)]
pub struct LoginResponse {
    access_token: String,
    token_type: &'static str,
    expires_in: i64,
}

pub async fn login(
    State(state): State<AppState>,
    Json(payload): Json<LoginRequest>,
) -> Result<Json<LoginResponse>, AppError> {
    if !verify_credentials(&state.config, &payload.username, &payload.password) {
        return Err(AppError::Unauthorized("invalid credentials".to_owned()));
    }

    let access_token = issue_token(&state.config)?;
    Ok(Json(LoginResponse {
        access_token,
        token_type: "Bearer",
        expires_in: TOKEN_TTL_SECONDS,
    }))
}

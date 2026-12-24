use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};

use crate::{error::AppError, state::AppState};

use super::{dto::{ServerRequest, ServerResponse}, service};

pub async fn list_servers(
    State(state): State<AppState>,
) -> Result<Json<Vec<ServerResponse>>, AppError> {
    Ok(Json(service::list(&state).await?))
}

pub async fn create_server(
    State(state): State<AppState>,
    Json(payload): Json<ServerRequest>,
) -> Result<(StatusCode, Json<ServerResponse>), AppError> {
    let server = service::create(&state, payload).await?;
    Ok((StatusCode::CREATED, Json(server)))
}

pub async fn get_server(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<Json<ServerResponse>, AppError> {
    Ok(Json(service::get(&state, id).await?))
}

pub async fn update_server(
    State(state): State<AppState>,
    Path(id): Path<i32>,
    Json(payload): Json<ServerRequest>,
) -> Result<Json<ServerResponse>, AppError> {
    Ok(Json(service::update(&state, id, payload).await?))
}

pub async fn reset_host_key(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<Json<ServerResponse>, AppError> {
    Ok(Json(service::reset_host_key(&state, id).await?))
}

pub async fn delete_server(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<StatusCode, AppError> {
    service::delete(&state, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

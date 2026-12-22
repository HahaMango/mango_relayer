use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};

use crate::{error::AppError, state::AppState};

use super::{
    dto::{CreateSoftwareRequest, SoftwareResponse, UpdateSoftwareRequest},
    service,
};

pub async fn list_software(
    State(state): State<AppState>,
) -> Result<Json<Vec<SoftwareResponse>>, AppError> {
    Ok(Json(service::list(&state).await?))
}

pub async fn create_software(
    State(state): State<AppState>,
    Json(payload): Json<CreateSoftwareRequest>,
) -> Result<(StatusCode, Json<SoftwareResponse>), AppError> {
    let software = service::create(&state, payload).await?;
    Ok((StatusCode::CREATED, Json(software)))
}

pub async fn get_software(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<Json<SoftwareResponse>, AppError> {
    Ok(Json(service::get(&state, id).await?))
}

pub async fn update_software(
    State(state): State<AppState>,
    Path(id): Path<i32>,
    Json(payload): Json<UpdateSoftwareRequest>,
) -> Result<Json<SoftwareResponse>, AppError> {
    Ok(Json(service::update(&state, id, payload).await?))
}

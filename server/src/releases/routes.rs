use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use uuid::Uuid;

use crate::{error::AppError, state::AppState};

use super::{
    dto::{CreateReleaseRequest, ReleaseBatchDetail, ReleaseBatchSummary, ReleaseListQuery},
    service,
};

pub async fn create_release(
    State(state): State<AppState>,
    Path((software_id, version_id)): Path<(i32, i32)>,
    Json(payload): Json<CreateReleaseRequest>,
) -> Result<(StatusCode, Json<ReleaseBatchDetail>), AppError> {
    let detail = service::create_manual(&state, software_id, version_id, payload).await?;
    Ok((StatusCode::CREATED, Json(detail)))
}

pub async fn list_releases(
    State(state): State<AppState>,
    Query(query): Query<ReleaseListQuery>,
) -> Result<Json<Vec<ReleaseBatchSummary>>, AppError> {
    Ok(Json(service::list_batches(&state, query).await?))
}

pub async fn get_release(
    State(state): State<AppState>,
    Path(batch_id): Path<Uuid>,
) -> Result<Json<ReleaseBatchDetail>, AppError> {
    Ok(Json(service::get_batch(&state, batch_id).await?))
}

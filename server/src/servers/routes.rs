use axum::{extract::State, Json};

use crate::{error::AppError, state::AppState};

use super::dto::ServerResponse;
use super::repository;

pub async fn list_servers(
    State(state): State<AppState>,
) -> Result<Json<Vec<ServerResponse>>, AppError> {
    let mut conn = state.db.acquire().await?;
    let servers = repository::list_servers(&mut conn).await?;
    Ok(Json(
        servers.into_iter().map(ServerResponse::from).collect(),
    ))
}

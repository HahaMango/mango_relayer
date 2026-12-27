use axum::{
    body::Body,
    extract::{Multipart, Path, State},
    http::{header, HeaderValue, StatusCode},
    response::Response,
    Json,
};

use crate::{error::AppError, state::AppState};

use super::{
    dto::{LatestVersionScriptResponse, SoftwareVersionResponse},
    service::{self, ArtifactDownload},
};

pub async fn list_versions(
    State(state): State<AppState>,
    Path(software_id): Path<i32>,
) -> Result<Json<Vec<SoftwareVersionResponse>>, AppError> {
    Ok(Json(service::list(&state, software_id).await?))
}

pub async fn get_latest_script(
    State(state): State<AppState>,
    Path(software_id): Path<i32>,
) -> Result<Json<LatestVersionScriptResponse>, AppError> {
    Ok(Json(service::latest_script(&state, software_id).await?))
}

pub async fn create_version(
    State(state): State<AppState>,
    Path(software_id): Path<i32>,
    multipart: Multipart,
) -> Result<(StatusCode, Json<SoftwareVersionResponse>), AppError> {
    let version = service::create(&state, software_id, multipart).await?;
    Ok((StatusCode::CREATED, Json(version)))
}

pub async fn get_version(
    State(state): State<AppState>,
    Path((software_id, version_id)): Path<(i32, i32)>,
) -> Result<Json<SoftwareVersionResponse>, AppError> {
    Ok(Json(service::get(&state, software_id, version_id).await?))
}

pub async fn delete_version(
    State(state): State<AppState>,
    Path((software_id, version_id)): Path<(i32, i32)>,
) -> Result<StatusCode, AppError> {
    service::delete(&state, software_id, version_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn download_artifact(
    State(state): State<AppState>,
    Path((software_id, version_id)): Path<(i32, i32)>,
) -> Result<Response, AppError> {
    let artifact = service::open_artifact(&state, software_id, version_id).await?;
    build_artifact_response(artifact)
}

fn build_artifact_response(artifact: ArtifactDownload) -> Result<Response, AppError> {
    let mut response = Response::new(Body::from_stream(artifact.stream));
    *response.status_mut() = StatusCode::OK;

    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/octet-stream"),
    );
    if let Ok(value) = HeaderValue::from_str(&artifact.size.to_string()) {
        headers.insert(header::CONTENT_LENGTH, value);
    }
    let disposition = content_disposition(&artifact.name);
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&disposition)
            .unwrap_or_else(|_| HeaderValue::from_static("attachment")),
    );

    Ok(response)
}

fn content_disposition(filename: &str) -> String {
    let fallback: String = filename
        .chars()
        .map(|character| {
            if character.is_ascii()
                && !character.is_ascii_control()
                && character != '"'
                && character != '\\'
            {
                character
            } else {
                '_'
            }
        })
        .collect();
    let fallback = if fallback.is_empty() {
        "artifact".to_owned()
    } else {
        fallback
    };
    format!(
        "attachment; filename=\"{}\"; filename*=UTF-8''{}",
        fallback,
        percent_encode(filename)
    )
}

fn percent_encode(value: &str) -> String {
    let mut encoded = String::new();
    for byte in value.as_bytes() {
        let byte = *byte;
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

use axum::{
    extract::DefaultBodyLimit,
    http::{header, HeaderValue, Method},
    middleware,
    routing::{get, post},
    Router,
};
use tower_http::cors::{AllowOrigin, CorsLayer};

use crate::{
    auth, releases, routes, servers, software, state::AppState, versions,
};

pub fn build_router(state: AppState) -> Router {
    let cors = cors_layer(&state.config.cors_origins);

    let public = Router::new()
        .route("/health", get(routes::health::health))
        .route("/api/v1/auth/login", post(auth::routes::login));

    let protected = Router::new()
        .route(
            "/api/v1/servers",
            get(servers::routes::list_servers).post(servers::routes::create_server),
        )
        .route(
            "/api/v1/servers/{id}",
            get(servers::routes::get_server)
                .post(servers::routes::update_server)
                .delete(servers::routes::delete_server),
        )
        .route(
            "/api/v1/servers/{id}/host-key/reset",
            post(servers::routes::reset_host_key),
        )
        .route(
            "/api/v1/software",
            get(software::routes::list_software).post(software::routes::create_software),
        )
        .route(
            "/api/v1/software/{id}",
            get(software::routes::get_software).post(software::routes::update_software),
        )
        .route(
            "/api/v1/software/{software_id}/versions",
            get(versions::routes::list_versions)
                .post(versions::routes::create_version)
                .layer(DefaultBodyLimit::disable()),
        )
        .route(
            "/api/v1/software/{software_id}/versions/latest/script",
            get(versions::routes::get_latest_script),
        )
        .route(
            "/api/v1/software/{software_id}/versions/{version_id}",
            get(versions::routes::get_version).delete(versions::routes::delete_version),
        )
        .route(
            "/api/v1/software/{software_id}/versions/{version_id}/artifact",
            get(versions::routes::download_artifact),
        )
        .route(
            "/api/v1/software/{software_id}/versions/{version_id}/releases",
            post(releases::routes::create_release),
        )
        .route("/api/v1/releases", get(releases::routes::list_releases))
        .route(
            "/api/v1/releases/{batch_id}",
            get(releases::routes::get_release),
        )
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            auth::middleware::require_auth,
        ));

    public
        .merge(protected)
        .layer(cors)
        .with_state(state)
}

fn cors_layer(origins: &[String]) -> CorsLayer {
    let allowed: Vec<HeaderValue> = origins
        .iter()
        .filter_map(|origin| origin.parse::<HeaderValue>().ok())
        .collect();

    CorsLayer::new()
        .allow_origin(AllowOrigin::list(allowed))
        .allow_methods([Method::GET, Method::POST, Method::DELETE, Method::OPTIONS])
        .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE])
        .expose_headers([header::CONTENT_DISPOSITION, header::CONTENT_LENGTH])
}

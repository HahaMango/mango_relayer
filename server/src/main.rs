mod app;
mod archive;
mod auth;
mod config;
mod error;
mod limits;
mod releases;
mod routes;
mod servers;
mod software;
mod state;
mod storage;
mod versions;

use std::error::Error;
use std::sync::Arc;

use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;
use tracing::info;
use tracing_subscriber::EnvFilter;

use crate::{config::Config, state::AppState, storage::StorageRegistry};

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    if std::path::Path::new(".env").exists() {
        dotenvy::dotenv()?;
    }

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let config = Config::from_env()?;
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&config.database_url)
        .await?;

    sqlx::migrate!("./migrations").run(&pool).await?;
    info!("database migrations applied");

    releases::service::recover_interrupted(&pool, &config.artifact_dir).await?;

    let listener = TcpListener::bind(config.addr).await?;
    info!(address = %listener.local_addr()?, "server listening");

    let storage = Arc::new(StorageRegistry::new(config.artifact_dir.clone())?);
    let state = AppState::new(pool, config, storage);
    axum::serve(listener, app::build_router(state))
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    Ok(())
}

async fn shutdown_signal() {
    if let Err(error) = tokio::signal::ctrl_c().await {
        tracing::error!(%error, "failed to listen for shutdown signal");
    }
}

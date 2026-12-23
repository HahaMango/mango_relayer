use std::sync::Arc;

use sqlx::PgPool;

use crate::{config::Config, storage::StorageRegistry};

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub config: Arc<Config>,
    pub storage: Arc<StorageRegistry>,
}

impl AppState {
    pub fn new(db: PgPool, config: Config, storage: Arc<StorageRegistry>) -> Self {
        Self {
            db,
            config: Arc::new(config),
            storage,
        }
    }
}

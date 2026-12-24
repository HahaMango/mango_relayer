use std::sync::Arc;

use sqlx::PgPool;

use crate::{archive::ArchiveRegistry, config::Config, storage::StorageRegistry};

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub config: Arc<Config>,
    pub storage: Arc<StorageRegistry>,
    pub archives: Arc<ArchiveRegistry>,
}

impl AppState {
    pub fn new(db: PgPool, config: Config, storage: Arc<StorageRegistry>) -> Self {
        Self {
            db,
            config: Arc::new(config),
            storage,
            archives: Arc::new(ArchiveRegistry::new()),
        }
    }
}

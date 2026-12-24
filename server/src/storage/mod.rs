mod local;

use std::{collections::HashMap, fmt, path::PathBuf, pin::Pin, sync::Arc};

use async_trait::async_trait;
use axum::body::Bytes;
use futures_util::Stream;

pub use local::LocalStorage;

pub type ArtifactStream<'a> = Pin<Box<dyn Stream<Item = Result<Bytes, StorageError>> + Send + 'a>>;

#[derive(Debug)]
pub enum StorageError {
    NotFound,
    TooLarge,
    InvalidKey,
    InvalidInput(String),
    UnknownBackend(String),
    Io(String),
}

impl fmt::Display for StorageError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound => write!(formatter, "artifact not found"),
            Self::TooLarge => write!(formatter, "artifact exceeds size limit"),
            Self::InvalidKey => write!(formatter, "invalid artifact key"),
            Self::InvalidInput(message) => write!(formatter, "{message}"),
            Self::UnknownBackend(kind) => write!(formatter, "unknown storage backend: {kind}"),
            Self::Io(message) => write!(formatter, "artifact storage error: {message}"),
        }
    }
}

impl std::error::Error for StorageError {}

#[derive(Debug, Clone)]
pub struct StoredArtifact {
    pub size: u64,
    pub sha256: String,
}

#[async_trait]
pub trait ArtifactStorage: Send + Sync {
    fn kind(&self) -> &str;

    async fn put(
        &self,
        key: &str,
        stream: ArtifactStream<'_>,
    ) -> Result<StoredArtifact, StorageError>;

    async fn open(&self, key: &str) -> Result<ArtifactStream<'static>, StorageError>;

    async fn delete(&self, key: &str) -> Result<(), StorageError>;

    fn local_path(&self, _key: &str) -> Option<PathBuf> {
        None
    }
}

pub struct StorageRegistry {
    backends: HashMap<String, Arc<dyn ArtifactStorage>>,
    default_backend: String,
}

impl StorageRegistry {
    pub fn new(artifact_dir: PathBuf) -> Result<Self, StorageError> {
        let local = LocalStorage::new(artifact_dir)?;
        let default_backend = local.kind().to_owned();
        let mut backends: HashMap<String, Arc<dyn ArtifactStorage>> = HashMap::new();
        backends.insert(default_backend.clone(), Arc::new(local));
        Ok(Self {
            backends,
            default_backend,
        })
    }

    #[allow(dead_code)]
    pub fn register(&mut self, backend: Arc<dyn ArtifactStorage>) {
        self.backends.insert(backend.kind().to_owned(), backend);
    }

    pub fn default_backend(&self) -> Result<Arc<dyn ArtifactStorage>, StorageError> {
        self.get(&self.default_backend)
    }

    pub fn get(&self, kind: &str) -> Result<Arc<dyn ArtifactStorage>, StorageError> {
        self.backends
            .get(kind)
            .cloned()
            .ok_or_else(|| StorageError::UnknownBackend(kind.to_owned()))
    }
}

use std::{
    io,
    path::{Component, Path, PathBuf},
};

use async_trait::async_trait;
use axum::body::Bytes;
use futures_util::{stream, StreamExt};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use uuid::Uuid;

use super::{ArtifactStorage, ArtifactStream, StorageError, StoredArtifact};

pub struct LocalStorage {
    root: PathBuf,
}

impl LocalStorage {
    pub fn new(root: PathBuf) -> Result<Self, StorageError> {
        std::fs::create_dir_all(&root).map_err(io_error)?;
        let root = std::fs::canonicalize(&root).map_err(io_error)?;
        if !root.is_dir() {
            return Err(StorageError::Io(
                "artifact directory is not a directory".to_owned(),
            ));
        }
        Ok(Self { root })
    }

    fn resolve_key(&self, key: &str) -> Result<PathBuf, StorageError> {
        if key.is_empty() || key.contains('\\') || key.contains(':') {
            return Err(StorageError::InvalidKey);
        }

        let path = Path::new(key);
        if path.is_absolute() {
            return Err(StorageError::InvalidKey);
        }

        let mut resolved = self.root.clone();
        let mut segments = 0usize;
        for component in path.components() {
            match component {
                Component::Normal(part) => {
                    let part = part.to_str().ok_or(StorageError::InvalidKey)?;
                    if part.is_empty() || part == "." || part == ".." {
                        return Err(StorageError::InvalidKey);
                    }
                    resolved.push(part);
                    segments += 1;
                }
                _ => return Err(StorageError::InvalidKey),
            }
        }

        if segments == 0 || !resolved.starts_with(&self.root) {
            return Err(StorageError::InvalidKey);
        }

        Ok(resolved)
    }
}

#[async_trait]
impl ArtifactStorage for LocalStorage {
    fn kind(&self) -> &str {
        "local"
    }

    fn local_path(&self, key: &str) -> Option<PathBuf> {
        self.resolve_key(key).ok()
    }

    async fn put(
        &self,
        key: &str,
        mut stream: ArtifactStream<'_>,
    ) -> Result<StoredArtifact, StorageError> {
        let destination = self.resolve_key(key)?;
        let parent = destination
            .parent()
            .ok_or(StorageError::InvalidKey)?
            .to_path_buf();
        tokio::fs::create_dir_all(&parent).await.map_err(io_error)?;

        let file_name = destination
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("artifact");
        let temp_path = parent.join(format!(".{file_name}.{}.tmp", Uuid::new_v4()));

        let mut file = tokio::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp_path)
            .await
            .map_err(io_error)?;

        let mut hasher = Sha256::new();
        let mut size = 0u64;
        let write_result = async {
            while let Some(chunk) = stream.next().await {
                let chunk = chunk?;
                size = size
                    .checked_add(chunk.len() as u64)
                    .ok_or(StorageError::TooLarge)?;
                hasher.update(&chunk);
                file.write_all(&chunk).await.map_err(io_error)?;
            }
            file.flush().await.map_err(io_error)?;
            Ok::<(), StorageError>(())
        }
        .await;

        drop(file);

        if let Err(error) = write_result {
            let _ = tokio::fs::remove_file(&temp_path).await;
            return Err(error);
        }

        if let Err(error) = tokio::fs::rename(&temp_path, &destination).await {
            let _ = tokio::fs::remove_file(&temp_path).await;
            return Err(io_error(error));
        }

        Ok(StoredArtifact {
            size,
            sha256: format!("{:x}", hasher.finalize()),
        })
    }

    async fn open(&self, key: &str) -> Result<ArtifactStream<'static>, StorageError> {
        let path = self.resolve_key(key)?;
        let file = tokio::fs::File::open(&path).await.map_err(|error| {
            if error.kind() == io::ErrorKind::NotFound {
                StorageError::NotFound
            } else {
                io_error(error)
            }
        })?;

        let stream = stream::unfold(Some(file), |state| async move {
            let Some(mut file) = state else {
                return None;
            };
            let mut buffer = vec![0u8; 64 * 1024];
            match file.read(&mut buffer).await {
                Ok(0) => None,
                Ok(read) => {
                    buffer.truncate(read);
                    Some((Ok(Bytes::from(buffer)), Some(file)))
                }
                Err(error) => Some((Err(io_error(error)), None)),
            }
        });

        Ok(Box::pin(stream))
    }

    async fn delete(&self, key: &str) -> Result<(), StorageError> {
        let path = self.resolve_key(key)?;
        match tokio::fs::remove_file(&path).await {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(io_error(error)),
        }
    }
}

fn io_error(error: io::Error) -> StorageError {
    StorageError::Io(error.to_string())
}

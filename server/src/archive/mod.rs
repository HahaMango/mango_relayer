mod tar_extractor;
mod zip_extractor;

use std::{
    collections::HashMap,
    fmt,
    fs::{self, File},
    io::{self, BufWriter, Read, Write},
    path::{Component, Path},
    sync::Arc,
};

use sha2::{Digest, Sha256};

use crate::limits::{ARCHIVE_MAX_ENTRIES, ARCHIVE_MAX_PATH_BYTES, ARCHIVE_MAX_TOTAL_BYTES};

pub use tar_extractor::{Compression, TarExtractor};
pub use zip_extractor::ZipExtractor;

#[derive(Debug, Clone, Copy)]
pub struct ExtractLimits {
    pub max_total_bytes: u64,
    pub max_entries: u64,
    pub max_path_bytes: usize,
}

impl Default for ExtractLimits {
    fn default() -> Self {
        Self {
            max_total_bytes: ARCHIVE_MAX_TOTAL_BYTES,
            max_entries: ARCHIVE_MAX_ENTRIES,
            max_path_bytes: ARCHIVE_MAX_PATH_BYTES,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    File,
    Directory,
}

#[derive(Debug, Clone)]
pub struct ExtractedEntry {
    pub path: String,
    pub kind: EntryKind,
    pub size: u64,
    pub mode: u32,
    pub sha256: String,
}

#[derive(Debug, Default)]
pub struct ExtractedTree {
    pub entries: Vec<ExtractedEntry>,
    pub total_bytes: u64,
}

#[derive(Debug)]
pub enum ExtractError {
    Unsupported(String),
    Corrupted(String),
    UnsafeEntry(String),
    LimitExceeded(String),
    Io(String),
}

impl fmt::Display for ExtractError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported(message)
            | Self::Corrupted(message)
            | Self::UnsafeEntry(message)
            | Self::LimitExceeded(message)
            | Self::Io(message) => write!(formatter, "{message}"),
        }
    }
}

impl std::error::Error for ExtractError {}

pub trait ArchiveExtractor: Send + Sync {
    fn extract(
        &self,
        archive: &Path,
        dest: &Path,
        limits: &ExtractLimits,
    ) -> Result<ExtractedTree, ExtractError>;
}

pub struct ArchiveRegistry {
    extractors: HashMap<&'static str, Arc<dyn ArchiveExtractor>>,
}

impl ArchiveRegistry {
    pub fn new() -> Self {
        let zip: Arc<dyn ArchiveExtractor> = Arc::new(ZipExtractor);
        let mut extractors: HashMap<&'static str, Arc<dyn ArchiveExtractor>> = HashMap::new();
        for extension in ["zip", "jar", "war"] {
            extractors.insert(extension, Arc::clone(&zip));
        }

        let tar_variants = [
            ("tar", Compression::None),
            ("tar.gz", Compression::Gzip),
            ("tgz", Compression::Gzip),
            ("tar.bz2", Compression::Bzip2),
            ("tbz2", Compression::Bzip2),
            ("tar.xz", Compression::Xz),
            ("txz", Compression::Xz),
            ("tar.zst", Compression::Zstd),
            ("zst", Compression::Zstd),
        ];
        for (extension, compression) in tar_variants {
            extractors.insert(extension, Arc::new(TarExtractor::new(compression)));
        }

        Self { extractors }
    }

    pub fn get(&self, extension: Option<&str>) -> Result<Arc<dyn ArchiveExtractor>, ExtractError> {
        let extension = extension.unwrap_or("");
        self.extractors
            .get(extension)
            .cloned()
            .ok_or_else(|| {
                ExtractError::Unsupported(format!(
                    "unsupported archive format: {}",
                    if extension.is_empty() { "(none)" } else { extension }
                ))
            })
    }
}

pub(crate) struct Extraction<'a> {
    dest: &'a Path,
    limits: ExtractLimits,
    tree: ExtractedTree,
}

impl<'a> Extraction<'a> {
    pub(crate) fn new(dest: &'a Path, limits: ExtractLimits) -> Result<Self, ExtractError> {
        fs::create_dir_all(dest).map_err(io_error)?;
        Ok(Self {
            dest,
            limits,
            tree: ExtractedTree::default(),
        })
    }

    pub(crate) fn add_dir(&mut self, raw: &str, mode: u32) -> Result<(), ExtractError> {
        let Some(parts) = self.register(raw)? else {
            return Ok(());
        };
        fs::create_dir_all(self.destination(&parts)).map_err(io_error)?;
        self.tree.entries.push(ExtractedEntry {
            path: parts.join("/"),
            kind: EntryKind::Directory,
            size: 0,
            mode: mode & 0o777,
            sha256: String::new(),
        });
        Ok(())
    }

    pub(crate) fn add_file<R: Read>(
        &mut self,
        raw: &str,
        mode: u32,
        reader: &mut R,
    ) -> Result<(), ExtractError> {
        let Some(parts) = self.register(raw)? else {
            return Ok(());
        };
        let destination = self.destination(&parts);
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent).map_err(io_error)?;
        }
        let file = File::create(&destination).map_err(io_error)?;

        let remaining = self.limits.max_total_bytes - self.tree.total_bytes;
        let mut writer = HashingWriter {
            inner: BufWriter::new(file),
            hasher: Sha256::new(),
        };
        let copied = io::copy(&mut reader.by_ref().take(remaining + 1), &mut writer)
            .map_err(|error| ExtractError::Corrupted(format!("failed to read {raw}: {error}")))?;
        writer.inner.flush().map_err(io_error)?;
        if copied > remaining {
            return Err(ExtractError::LimitExceeded(
                "archive exceeds total size limit".to_owned(),
            ));
        }

        self.tree.total_bytes += copied;
        self.tree.entries.push(ExtractedEntry {
            path: parts.join("/"),
            kind: EntryKind::File,
            size: copied,
            mode: mode & 0o777,
            sha256: to_hex(&writer.hasher.finalize()),
        });
        Ok(())
    }

    pub(crate) fn finish(self) -> ExtractedTree {
        self.tree
    }

    fn register(&self, raw: &str) -> Result<Option<Vec<String>>, ExtractError> {
        if self.tree.entries.len() as u64 >= self.limits.max_entries {
            return Err(ExtractError::LimitExceeded(
                "archive exceeds entry count limit".to_owned(),
            ));
        }
        let parts = normalize_entry_path(raw, self.limits.max_path_bytes)?;
        Ok((!parts.is_empty()).then_some(parts))
    }

    fn destination(&self, parts: &[String]) -> std::path::PathBuf {
        parts
            .iter()
            .fold(self.dest.to_path_buf(), |path, part| path.join(part))
    }
}

pub(crate) fn normalize_entry_path(raw: &str, max_bytes: usize) -> Result<Vec<String>, ExtractError> {
    if raw.len() > max_bytes {
        return Err(ExtractError::LimitExceeded(format!(
            "archive path is too long: {raw}"
        )));
    }
    if raw.contains('\\') || raw.contains('\0') || raw.starts_with('/') {
        return Err(ExtractError::UnsafeEntry(format!("unsafe archive path: {raw}")));
    }

    let mut parts = Vec::new();
    for component in Path::new(raw).components() {
        match component {
            Component::Normal(part) => {
                let part = part
                    .to_str()
                    .ok_or_else(|| ExtractError::UnsafeEntry(format!("unsafe archive path: {raw}")))?;
                parts.push(part.to_owned());
            }
            Component::CurDir => {}
            _ => {
                return Err(ExtractError::UnsafeEntry(format!(
                    "unsafe archive path: {raw}"
                )))
            }
        }
    }
    Ok(parts)
}

pub(crate) fn io_error(error: io::Error) -> ExtractError {
    ExtractError::Io(error.to_string())
}

pub(crate) fn corrupted(error: impl fmt::Display) -> ExtractError {
    ExtractError::Corrupted(format!("archive is corrupted or unreadable: {error}"))
}

fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

struct HashingWriter<W: Write> {
    inner: W,
    hasher: Sha256,
}

impl<W: Write> Write for HashingWriter<W> {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        let written = self.inner.write(buffer)?;
        self.hasher.update(&buffer[..written]);
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

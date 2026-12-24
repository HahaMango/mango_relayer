use std::{
    fs::File,
    io::{BufReader, Read},
    path::Path,
};

use super::{
    corrupted, io_error, ArchiveExtractor, ExtractError, ExtractLimits, ExtractedTree, Extraction,
};

#[derive(Debug, Clone, Copy)]
pub enum Compression {
    None,
    Gzip,
    Bzip2,
    Xz,
    Zstd,
}

pub struct TarExtractor {
    compression: Compression,
}

impl TarExtractor {
    pub fn new(compression: Compression) -> Self {
        Self { compression }
    }
}

impl ArchiveExtractor for TarExtractor {
    fn extract(
        &self,
        archive: &Path,
        dest: &Path,
        limits: &ExtractLimits,
    ) -> Result<ExtractedTree, ExtractError> {
        let file = BufReader::new(File::open(archive).map_err(io_error)?);
        let reader: Box<dyn Read> = match self.compression {
            Compression::None => Box::new(file),
            Compression::Gzip => Box::new(flate2::read::GzDecoder::new(file)),
            Compression::Bzip2 => Box::new(bzip2::read::BzDecoder::new(file)),
            Compression::Xz => Box::new(xz2::read::XzDecoder::new(file)),
            Compression::Zstd => Box::new(zstd::stream::read::Decoder::with_buffer(file).map_err(corrupted)?),
        };

        let mut tar = tar::Archive::new(reader);
        let mut extraction = Extraction::new(dest, *limits)?;
        for entry in tar.entries().map_err(corrupted)? {
            let mut entry = entry.map_err(corrupted)?;
            let kind = entry.header().entry_type();
            let mode = entry.header().mode().map_err(corrupted)?;
            let raw = entry
                .path()
                .map_err(corrupted)?
                .to_string_lossy()
                .into_owned();

            if kind.is_symlink() || kind.is_hard_link() {
                return Err(ExtractError::UnsafeEntry(format!(
                    "links are not allowed: {raw}"
                )));
            }
            if kind.is_dir() {
                extraction.add_dir(&raw, mode)?;
            } else if kind.is_file() {
                extraction.add_file(&raw, mode, &mut entry)?;
            } else {
                return Err(ExtractError::UnsafeEntry(format!(
                    "unsupported entry type: {raw}"
                )));
            }
        }

        Ok(extraction.finish())
    }
}

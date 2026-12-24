use std::{fs::File, io::BufReader, path::Path};

use super::{
    corrupted, io_error, ArchiveExtractor, ExtractError, ExtractLimits, ExtractedTree, Extraction,
};

pub struct ZipExtractor;

impl ArchiveExtractor for ZipExtractor {
    fn extract(
        &self,
        archive: &Path,
        dest: &Path,
        limits: &ExtractLimits,
    ) -> Result<ExtractedTree, ExtractError> {
        let file = File::open(archive).map_err(io_error)?;
        let mut zip = zip::ZipArchive::new(BufReader::new(file)).map_err(corrupted)?;
        let mut extraction = Extraction::new(dest, *limits)?;

        for index in 0..zip.len() {
            let mut entry = zip.by_index(index).map_err(corrupted)?;
            let raw = entry.name().map_err(corrupted)?.into_owned();
            if entry.is_symlink() {
                return Err(ExtractError::UnsafeEntry(format!(
                    "symbolic links are not allowed: {raw}"
                )));
            }
            let mode = entry.unix_mode().unwrap_or(0o644);
            if entry.is_dir() {
                extraction.add_dir(&raw, mode)?;
            } else {
                extraction.add_file(&raw, mode, &mut entry)?;
            }
        }

        Ok(extraction.finish())
    }
}

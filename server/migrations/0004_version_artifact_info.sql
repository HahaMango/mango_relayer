ALTER TABLE software_versions
  ADD COLUMN artifact_ext VARCHAR(32) NULL,
  ADD COLUMN artifact_type VARCHAR(16) NOT NULL DEFAULT 'other',
  ADD COLUMN post_script TEXT NULL;

ALTER TABLE software_versions
  ADD CONSTRAINT software_versions_artifact_type_check
  CHECK (artifact_type IN ('binary', 'archive', 'other'));

UPDATE software_versions
SET artifact_ext = CASE
    WHEN lower(artifact_name) ~ '\.tar\.gz$' THEN 'tar.gz'
    WHEN lower(artifact_name) ~ '\.tar\.xz$' THEN 'tar.xz'
    WHEN lower(artifact_name) ~ '\.tar\.bz2$' THEN 'tar.bz2'
    WHEN lower(artifact_name) ~ '\.tar\.zst$' THEN 'tar.zst'
    ELSE CASE
      WHEN length(lower(substring(artifact_name from '\.([A-Za-z0-9+_-]+)$'))) <= 32
        THEN lower(substring(artifact_name from '\.([A-Za-z0-9+_-]+)$'))
      ELSE NULL
    END
  END;

UPDATE software_versions
SET artifact_type = CASE
    WHEN artifact_ext IN (
      'zip', 'tar', 'gz', 'tgz', 'tar.gz', 'bz2', 'tbz2', 'tar.bz2', 'xz', 'txz',
      'tar.xz', '7z', 'rar', 'zst', 'zstd', 'tar.zst', 'tar.zstd', 'lz', 'lzma',
      'cab', 'iso', 'jar', 'war'
    ) THEN 'archive'
    WHEN artifact_ext IN (
      'exe', 'msi', 'bin', 'deb', 'rpm', 'apk', 'dmg', 'pkg', 'appimage', 'elf',
      'dll', 'so', 'dylib', 'class', 'com', 'wasm'
    ) THEN 'binary'
    ELSE 'other'
  END;

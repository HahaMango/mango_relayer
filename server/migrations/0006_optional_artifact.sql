ALTER TABLE software_versions
  ALTER COLUMN artifact_storage DROP NOT NULL,
  ALTER COLUMN artifact_storage DROP DEFAULT,
  ALTER COLUMN artifact_key DROP NOT NULL,
  ALTER COLUMN artifact_name DROP NOT NULL,
  ALTER COLUMN artifact_size DROP NOT NULL,
  ALTER COLUMN artifact_sha256 DROP NOT NULL,
  ALTER COLUMN artifact_type DROP NOT NULL,
  ALTER COLUMN artifact_type DROP DEFAULT;

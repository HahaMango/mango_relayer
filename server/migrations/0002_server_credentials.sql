ALTER TABLE servers
  ADD COLUMN credential_ciphertext    BYTEA NULL,
  ADD COLUMN credential_nonce         BYTEA NULL,
  ADD COLUMN credential_key_version   SMALLINT NULL,
  ADD COLUMN credential_updated_at    TIMESTAMP NULL;

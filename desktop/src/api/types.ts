export interface Server {
  id: number;
  name: string;
  host: string;
  port: number;
  login_user: string;
  environment: string;
  auth_type: "key" | "password";
  has_credential: boolean;
  credential_updated_at: string | null;
  created_at: string;
  updated_at: string;
}

export interface ServerInput {
  name: string;
  host: string;
  port: number;
  login_user: string;
  environment: string;
  auth_type: "key" | "password";
  password?: string;
  private_key?: string;
  passphrase?: string;
}

export interface Software {
  id: number;
  software_key: string;
  name: string;
  description: string | null;
  deploy_path: string | null;
  deploy_mode: "auto" | "manual";
  server_ids: number[];
  server_count: number;
  version_count: number;
  latest_version: string | null;
  created_at: string;
  updated_at: string;
}

export interface SoftwareInput {
  software_key: string;
  name: string;
  description: string;
  deploy_path: string;
  deploy_mode: "auto" | "manual";
  server_ids: number[];
}

export interface SoftwareVersion {
  id: number;
  software_id: number;
  version: string;
  notes: string | null;
  artifact_name: string;
  artifact_size: number;
  artifact_sha256: string;
  artifact_ext: string | null;
  artifact_type: "binary" | "archive" | "other";
  post_script: string | null;
  artifact_storage: string;
  created_at: string;
  updated_at: string;
}

export interface VersionInput {
  version: string;
  notes?: string;
  file: File;
  post_script?: string;
}

export interface ArtifactDownload {
  blob: Blob;
  filename: string;
}

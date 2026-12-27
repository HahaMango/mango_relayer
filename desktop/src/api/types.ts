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
  host_key_fingerprint: string | null;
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
  artifact_name: string | null;
  artifact_size: number | null;
  artifact_sha256: string | null;
  artifact_ext: string | null;
  artifact_type: "binary" | "archive" | "other" | null;
  post_script: string | null;
  artifact_storage: string | null;
  created_at: string;
  updated_at: string;
  latest_release_batch_id: string | null;
  latest_release_status: ReleaseBatchStatus | null;
  latest_release_created_at: string | null;
}

export interface LatestVersionScript {
  version: string | null;
  post_script: string | null;
}

export interface VersionInput {
  version: string;
  notes?: string;
  file?: File;
  post_script?: string;
}

export interface ArtifactDownload {
  blob: Blob;
  filename: string;
}

export type ReleaseRecordStatus = "pending" | "running" | "success" | "failed";

export type ReleaseBatchStatus = "running" | "success" | "failed" | "partial";

export interface ReleaseBatchSummary {
  batch_id: string;
  status: ReleaseBatchStatus;
  trigger: "auto" | "manual";
  software_id: number;
  software_name: string;
  version_id: number;
  version: string;
  server_count: number;
  success_count: number;
  failed_count: number;
  active_count: number;
  server_names: string[];
  error_messages: string[];
  created_at: string;
}

export interface ReleaseRecord {
  id: number;
  server_id: number;
  server_name: string;
  host: string;
  port: number;
  login_user: string;
  deploy_path: string;
  status: ReleaseRecordStatus;
  current_step: string | null;
  uploaded_bytes: number;
  total_bytes: number;
  completed_files: number;
  total_files: number;
  error_message: string | null;
  log_tail: string | null;
  created_at: string;
  started_at: string | null;
  finished_at: string | null;
}

export interface ReleaseBatchDetail {
  batch_id: string;
  status: ReleaseBatchStatus;
  trigger: "auto" | "manual";
  software_id: number;
  software_name: string;
  version_id: number;
  version: string;
  artifact_name: string | null;
  artifact_size: number | null;
  artifact_sha256: string | null;
  artifact_type: "binary" | "archive" | "other" | null;
  post_script: string | null;
  created_at: string;
  records: ReleaseRecord[];
}

export interface ReleaseListFilter {
  software_id?: number | null;
  version_id?: number | null;
  status?: ReleaseBatchStatus | null;
}

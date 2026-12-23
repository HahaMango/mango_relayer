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
  deploy_mode: "auto" | "manual";
  server_ids: number[];
}

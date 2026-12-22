export interface Server {
  id: number;
  name: string;
  host: string;
  port: number;
  login_user: string;
  environment: string;
  auth_type: "key" | "password";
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

export type SoftwarePatch = Partial<SoftwareInput>;

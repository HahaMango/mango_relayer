import { invoke } from "@tauri-apps/api/core";
import type {
  ArtifactDownload,
  LatestVersionScript,
  ReleaseBatchDetail,
  ReleaseBatchSummary,
  ReleaseListFilter,
  Server,
  ServerInput,
  Software,
  SoftwareInput,
  SoftwareVersion,
  VersionInput,
} from "./types";

const configuredBaseUrl = (import.meta.env.VITE_CLOUD_API_BASE_URL ?? "").trim();

export class ApiError extends Error {
  constructor(
    public readonly status: number,
    public readonly code: string,
    message: string,
  ) {
    super(message);
    this.name = "ApiError";
  }
}

export class UnauthorizedError extends ApiError {
  constructor(message = "登录已过期，请重新登录") {
    super(401, "unauthorized", message);
    this.name = "UnauthorizedError";
  }
}

type UnauthorizedHandler = () => void;

let unauthorizedHandler: UnauthorizedHandler | null = null;
let accessToken: string | null = null;

export function setUnauthorizedHandler(handler: UnauthorizedHandler) {
  unauthorizedHandler = handler;
}

function resolveBaseUrl(): string {
  if (!configuredBaseUrl) {
    throw new ApiError(0, "missing_api_base_url", "未配置云端 API 地址（VITE_CLOUD_API_BASE_URL）");
  }

  let parsed: URL;
  try {
    parsed = new URL(configuredBaseUrl);
  } catch {
    throw new ApiError(0, "invalid_api_base_url", "云端 API 地址格式无效");
  }

  const isHttps = parsed.protocol === "https:";
  const isDevLocalHttp =
    import.meta.env.DEV &&
    parsed.protocol === "http:" &&
    (parsed.hostname === "127.0.0.1" || parsed.hostname === "localhost" || parsed.hostname === "tauri.localhost");

  if (!isHttps && !isDevLocalHttp) {
    throw new ApiError(0, "insecure_api_base_url", "云端 API 地址必须使用 HTTPS");
  }

  return configuredBaseUrl.replace(/\/+$/, "");
}

export async function loadStoredToken(): Promise<string | null> {
  accessToken = await invoke<string | null>("load_access_token");
  return accessToken;
}

async function clearToken(): Promise<void> {
  accessToken = null;
  try {
    await invoke("clear_access_token");
  } catch {
    // The in-memory token is already discarded; failing to clear the keyring must not block logout.
  }
}

async function request<T>(path: string, init: RequestInit = {}, authenticated = true): Promise<T> {
  const headers = new Headers(init.headers);
  headers.set("Accept", "application/json");
  if (init.body !== undefined && !(init.body instanceof FormData)) {
    headers.set("Content-Type", "application/json");
  }
  if (authenticated) {
    if (!accessToken) {
      throw new UnauthorizedError("请先登录");
    }
    headers.set("Authorization", `Bearer ${accessToken}`);
  }

  let response: Response;
  try {
    response = await fetch(`${resolveBaseUrl()}${path}`, { ...init, headers });
  } catch (cause) {
    if (cause instanceof ApiError) {
      throw cause;
    }
    throw new ApiError(0, "network_error", "无法连接云端 API");
  }

  if (response.status === 401 && authenticated) {
    await clearToken();
    unauthorizedHandler?.();
    throw new UnauthorizedError();
  }

  const text = await response.text();
  let payload: unknown = null;
  if (text) {
    try {
      payload = JSON.parse(text);
    } catch {
      payload = null;
    }
  }

  if (!response.ok) {
    const errorBody = (payload as { error?: { code?: string; message?: string } } | null)?.error;
    throw new ApiError(
      response.status,
      errorBody?.code ?? "request_failed",
      errorBody?.message ?? `请求失败（${response.status}）`,
    );
  }

  return payload as T;
}

export const api = {
  async login(username: string, password: string): Promise<void> {
    const response = await request<{ access_token: string }>(
      "/api/v1/auth/login",
      {
        method: "POST",
        body: JSON.stringify({ username, password }),
      },
      false,
    );
    accessToken = response.access_token;
    await invoke("store_access_token", { token: response.access_token });
  },

  async logout(): Promise<void> {
    await clearToken();
  },

  isAuthenticated(): boolean {
    return accessToken !== null;
  },

  listServers(): Promise<Server[]> {
    return request<Server[]>("/api/v1/servers");
  },

  getServer(id: number): Promise<Server> {
    return request<Server>(`/api/v1/servers/${id}`);
  },

  createServer(input: ServerInput): Promise<Server> {
    return request<Server>("/api/v1/servers", {
      method: "POST",
      body: JSON.stringify(input),
    });
  },

  updateServer(id: number, input: ServerInput): Promise<Server> {
    return request<Server>(`/api/v1/servers/${id}`, {
      method: "POST",
      body: JSON.stringify(input),
    });
  },

  deleteServer(id: number): Promise<void> {
    return request<void>(`/api/v1/servers/${id}`, { method: "DELETE" });
  },

  resetServerHostKey(id: number): Promise<Server> {
    return request<Server>(`/api/v1/servers/${id}/host-key/reset`, { method: "POST" });
  },

  listSoftware(): Promise<Software[]> {
    return request<Software[]>("/api/v1/software");
  },

  getSoftware(id: number): Promise<Software> {
    return request<Software>(`/api/v1/software/${id}`);
  },

  createSoftware(input: SoftwareInput): Promise<Software> {
    return request<Software>("/api/v1/software", {
      method: "POST",
      body: JSON.stringify(input),
    });
  },

  updateSoftware(id: number, input: SoftwareInput): Promise<Software> {
    return request<Software>(`/api/v1/software/${id}`, {
      method: "POST",
      body: JSON.stringify(input),
    });
  },

  listVersions(softwareId: number): Promise<SoftwareVersion[]> {
    return request<SoftwareVersion[]>(`/api/v1/software/${softwareId}/versions`);
  },

  getLatestVersionScript(softwareId: number): Promise<LatestVersionScript> {
    return request<LatestVersionScript>(
      `/api/v1/software/${softwareId}/versions/latest/script`,
    );
  },

  getVersion(softwareId: number, versionId: number): Promise<SoftwareVersion> {
    return request<SoftwareVersion>(
      `/api/v1/software/${softwareId}/versions/${versionId}`,
    );
  },

  createVersion(softwareId: number, input: VersionInput): Promise<SoftwareVersion> {
    const form = new FormData();
    form.append("version", input.version);
    const notes = input.notes?.trim();
    if (notes) {
      form.append("notes", notes);
    }
    if (input.post_script?.trim()) {
      form.append("post_script", input.post_script);
    }
    if (input.file) {
      form.append("file", input.file);
    }
    return request<SoftwareVersion>(`/api/v1/software/${softwareId}/versions`, {
      method: "POST",
      body: form,
    });
  },

  deleteVersion(softwareId: number, versionId: number): Promise<void> {
    return request<void>(`/api/v1/software/${softwareId}/versions/${versionId}`, {
      method: "DELETE",
    });
  },

  createRelease(
    softwareId: number,
    versionId: number,
    serverIds: number[],
  ): Promise<ReleaseBatchDetail> {
    return request<ReleaseBatchDetail>(
      `/api/v1/software/${softwareId}/versions/${versionId}/releases`,
      {
        method: "POST",
        body: JSON.stringify({ server_ids: serverIds }),
      },
    );
  },

  listReleases(filter: ReleaseListFilter = {}): Promise<ReleaseBatchSummary[]> {
    const params = new URLSearchParams();
    if (filter.software_id != null) params.set("software_id", String(filter.software_id));
    if (filter.version_id != null) params.set("version_id", String(filter.version_id));
    if (filter.status) params.set("status", filter.status);
    const query = params.toString();
    return request<ReleaseBatchSummary[]>(`/api/v1/releases${query ? `?${query}` : ""}`);
  },

  getRelease(batchId: string): Promise<ReleaseBatchDetail> {
    return request<ReleaseBatchDetail>(`/api/v1/releases/${batchId}`);
  },

  async downloadVersionArtifact(
    softwareId: number,
    versionId: number,
  ): Promise<ArtifactDownload> {
    if (!accessToken) {
      throw new UnauthorizedError("请先登录");
    }

    let response: Response;
    try {
      response = await fetch(
        `${resolveBaseUrl()}/api/v1/software/${softwareId}/versions/${versionId}/artifact`,
        {
          headers: { Authorization: `Bearer ${accessToken}` },
        },
      );
    } catch (cause) {
      if (cause instanceof ApiError) {
        throw cause;
      }
      throw new ApiError(0, "network_error", "无法连接云端 API");
    }

    if (response.status === 401) {
      await clearToken();
      unauthorizedHandler?.();
      throw new UnauthorizedError();
    }

    if (!response.ok) {
      const text = await response.text();
      let payload: unknown = null;
      if (text) {
        try {
          payload = JSON.parse(text);
        } catch {
          payload = null;
        }
      }
      const errorBody = (payload as { error?: { code?: string; message?: string } } | null)?.error;
      throw new ApiError(
        response.status,
        errorBody?.code ?? "request_failed",
        errorBody?.message ?? `下载失败（${response.status}）`,
      );
    }

    const filename =
      parseFilename(response.headers.get("Content-Disposition")) ?? "artifact";
    const blob = await response.blob();
    return { blob, filename };
  },
};

function parseFilename(disposition: string | null): string | null {
  if (!disposition) {
    return null;
  }

  const encoded = /filename\*\s*=\s*UTF-8''([^;]+)/i.exec(disposition);
  if (encoded?.[1]) {
    try {
      const decoded = decodeURIComponent(encoded[1].trim().replace(/^"|"$/g, ""));
      if (decoded) {
        return decoded;
      }
    } catch {
      // Fall through to the plain filename parameter.
    }
  }

  const quoted = /filename="([^"]*)"/i.exec(disposition);
  if (quoted?.[1]) {
    return quoted[1];
  }

  const bare = /filename=([^;]+)/i.exec(disposition);
  const value = bare?.[1]?.trim();
  return value ? value : null;
}

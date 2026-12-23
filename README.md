# Mango Relayer

基于 Axum + PostgreSQL 的云端 API 服务，以及基于 Tauri 2 + Vue 的桌面客户端。

## 运行后端

```sh
cd server
cp .env.example .env
cargo run --bin hash_password -- "你的密码"
# 将输出写入 .env 的 MANGO_RELAYER_AUTH_PASSWORD_HASH，并配置 DATABASE_URL 和 JWT 密钥
cargo run
```

服务默认监听 `127.0.0.1:8080`，启动前会自动执行 PostgreSQL 迁移。

主要环境变量：

- `MANGO_RELAYER_ADDR`：监听地址，默认 `127.0.0.1:8080`
- `RUST_LOG`：日志级别
- `DATABASE_URL`：PostgreSQL 连接串
- `MANGO_RELAYER_AUTH_USERNAME`：单账号用户名
- `MANGO_RELAYER_AUTH_PASSWORD_HASH`：单账号密码的 BCrypt 哈希（在 `.env` 中用单引号包裹）
- `MANGO_RELAYER_JWT_SECRET`：JWT 签名密钥，至少 32 字节，由部署密钥机制提供
- `MANGO_RELAYER_CREDENTIAL_KEY`：服务器凭据的 AES-256-GCM 主密钥，Base64 编码的 32 字节随机数据（`openssl rand -base64 32` 生成）。缺失或无效时服务拒绝启动；丢失后已存凭据无法解密，需妥善备份
- `MANGO_RELAYER_ARTIFACT_DIR`：软件版本构建产物的本地存储目录，必需；启动时自动创建并校验可写，缺失或不可用时服务拒绝启动
- `MANGO_RELAYER_CORS_ORIGINS`：允许的客户端来源，逗号分隔

## API

- `GET /health`：健康检查
- `POST /api/v1/auth/login`：单账号登录，签发有效期 7200 秒的 Bearer JWT
- `GET /api/v1/servers`：服务器列表，不返回任何凭据值，仅含 `has_credential` 与 `credential_updated_at`
- `POST /api/v1/servers`：新建服务器，必须提供与 `auth_type` 匹配的凭据（`password`，或 `private_key` + 可选 `passphrase`），成功返回 `201`
- `GET /api/v1/servers/{id}`：服务器详情
- `POST /api/v1/servers/{id}`：全量更新服务器元数据；省略凭据字段则保留原凭据，提供则整体替换，切换 `auth_type` 必须同时提供新凭据
- `DELETE /api/v1/servers/{id}`：删除服务器及其凭据；仍被软件引用时返回 `409`
- `GET /api/v1/software`：受鉴权保护的软件列表
- `POST /api/v1/software`：新建软件
- `GET /api/v1/software/{id}`：软件详情，`version_count` 和 `latest_version` 来自真实版本记录
- `POST /api/v1/software/{id}`：全量更新软件，请求体与创建一致（`software_key`、`name`、`deploy_mode`、`server_ids` 必填）
- `GET /api/v1/software/{software_id}/versions`：软件版本列表，按版本号数值降序返回，不返回内部存储 key
- `POST /api/v1/software/{software_id}/versions`：创建版本并上传单个构建产物，使用 multipart 字段 `version`（必填）、`notes`（可选）和 `file`（必填），成功返回 `201`；版本号格式为 `x.x.x`（每段 `0..999`，不允许前导零），说明最长 1024 字符
- `GET /api/v1/software/{software_id}/versions/{version_id}`：版本详情及产物元数据（名称、大小、SHA-256、存储后端）
- `DELETE /api/v1/software/{software_id}/versions/{version_id}`：删除版本并清理其构建产物，成功返回 `204`
- `GET /api/v1/software/{software_id}/versions/{version_id}/artifact`：流式下载版本构建产物，响应带原始文件名和内容长度

版本创建后不可编辑或替换产物，需要修正时只能删除后重新创建。单个构建产物上限为 1 GiB，超限返回 `413`；服务端采用流式写入存储并计算 SHA-256，不将整个文件读入内存。部署反向代理或网关时需同步放宽请求体大小和超时限制。

除健康检查与登录外，请求需携带 `Authorization: Bearer <token>`。

## 桌面端

基于 Tauri 2 的桌面应用位于 `desktop/`，通过 HTTPS API 调用云端服务（JSON 与 multipart 上传）。

```sh
cd desktop
cp .env.example .env
# 将 VITE_CLOUD_API_BASE_URL 配置为 HTTPS 云端 API 地址
npm install
npm run tauri dev
```

访问令牌通过 Tauri 命令保存到操作系统凭据存储（Windows Credential Manager / macOS Keychain / Linux Secret Service），不写入浏览器存储。令牌过期或被拒绝时，客户端会清除令牌并要求重新登录。

运行 `npm run build` 可构建前端；运行 `npm run tauri build` 可打包桌面应用。
使用 Tauri 前需安装对应平台的构建依赖，详见
[Tauri 环境准备指南](https://v2.tauri.app/start/prerequisites/)。

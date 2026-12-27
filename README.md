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
- `POST /api/v1/software/{software_id}/versions`：创建版本，使用 multipart 字段 `version`（必填）、`notes`（可选）、`file`（可选，单个构建产物）和 `post_script`（可选，后执行脚本），`file` 与 `post_script` 至少填写一项（可同时填写），成功返回 `201`；版本号格式为 `x.x.x`（每段 `0..999`，不允许前导零），说明最长 1024 字符
- `GET /api/v1/software/{software_id}/versions/{version_id}`：版本详情及产物元数据（无产物时相关字段为 `null`）
- `DELETE /api/v1/software/{software_id}/versions/{version_id}`：删除版本并清理其构建产物（如有），成功返回 `204`
- `GET /api/v1/software/{software_id}/versions/{version_id}/artifact`：流式下载版本构建产物，响应带原始文件名和内容长度；无产物的版本返回未找到
- `POST /api/v1/software/{software_id}/versions/{version_id}/releases`：手动发布，请求体 `{ "server_ids": [1, 2] }`，须为软件关联服务器的非空子集，成功返回 `201` 与本次批次详情
- `GET /api/v1/releases`：发布批次列表，按创建时间倒序，支持 `software_id`、`version_id`、`status` 查询参数
- `GET /api/v1/releases/{batch_id}`：发布批次详情，包含每台目标服务器的步骤、上传进度、错误信息与日志末尾
- `POST /api/v1/servers/{id}/host-key/reset`：清除服务器已记录的主机指纹，下次发布时重新信任

版本创建后不可编辑或替换产物，需要修正时只能删除后重新创建；存在发布记录的版本不可删除。单个构建产物上限为 1 GiB，超限返回 `413`；服务端采用流式写入存储并计算 SHA-256，不将整个文件读入内存。部署反向代理或网关时需同步放宽请求体大小和超时限制。只填写后执行脚本的版本没有产物，发布时跳过解压、上传、校验与安装，直接在目标机 `deploy_path` 下执行脚本（该目录不存在时会先创建）。

### 归档支持格式

压缩包产物仅接受以下扩展名：`zip`、`jar`、`war`、`tar`、`tar.gz`、`tgz`、`tar.bz2`、`tbz2`、`tar.xz`、`txz`、`tar.zst`、`zst`。其他压缩格式（如 `7z`、`rar`、`iso`、`cab`）在创建版本时直接拒绝。创建版本时会对压缩包做一次只读试解压，拒绝损坏文件、绝对路径、`..` 越界路径、符号链接与硬链接，并限制解压总大小（2 GiB）与条目数（100000）。

### 发布行为

- `auto` 软件创建版本成功后，自动向该软件当前关联的全部服务器发布，发布失败不影响版本创建结果。
- `manual` 软件创建版本后不自动发布，需在版本列表点击“发布”并选择服务器；两种模式均可手动重新发布。
- 同一软件在同一台服务器上同时只允许一个进行中的发布，冲突的目标标记失败，同批次其他目标不受影响。
- 归档在云端解压一次，经 SFTP 上传到目标机 `deploy_path` 下的临时目录，校验 SHA-256 后合并覆盖安装，不删除已有文件，不在目标机解压；归档内相对路径直接映射到 `deploy_path`。
- 二进制产物安装为 `deploy_path/<原始文件名>` 并设置 `0755` 权限；安装后在 `deploy_path` 下执行后置脚本，失败或超时（300 秒）视为该目标失败，不回滚。仅脚本版本没有安装步骤，确保 `deploy_path` 存在后直接执行脚本。
- 失败的目标需由用户重新手动发布到该服务器；服务重启时未结束的发布记录会被标记为失败。
- 服务器需要有可用凭据。首次发布时自动记录主机指纹（TOFU），指纹变化时中止发布，可通过主机指纹重置接口清除后重新信任。远端需提供 `sha256sum` 与 `find` 命令。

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

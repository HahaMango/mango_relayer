# Mango Relayer

基于 Axum + PostgreSQL 的云端 API 服务，以及基于 Tauri 2 + Vue 的桌面客户端。

## 功能简介

Mango Relayer 是一个面向多台服务器的软件集中发布工具：

- **服务器管理**：登记目标服务器及其 SSH 凭据（密码或私钥 + 口令），凭据以 AES-256-GCM 加密存储，接口不返回凭据明文。
- **软件管理**：登记软件及其关联服务器，分为 `auto`（创建版本后自动发布到全部关联服务器）和 `manual`（手动选择服务器发布）两种模式。
- **版本管理**：为软件创建 `x.x.x` 版本，上传单个构建产物（压缩包或二进制）和后置执行脚本（至少一项）；服务端流式存储并计算 SHA-256，对压缩包做安全试解压校验，版本创建后不可修改。
- **发布部署**：云端将归档解压一次，经 SFTP 上传到目标服务器 `deploy_path` 下的临时目录，校验 SHA-256 后合并覆盖安装（不删除已有文件），再在 `deploy_path` 下执行后置脚本；支持仅脚本版本。
- **发布记录**：以批次记录每次发布，明细到每台服务器的步骤、上传进度、错误信息与日志末尾；失败的目标可手动重新发布。
- **安全校验**：单账号 JWT 登录，首次发布自动记录服务器主机指纹（TOFU），指纹变化时中止发布。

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

## 版本与发布约束

版本创建后不可编辑或替换产物，需要修正时只能删除后重新创建；存在发布记录的版本不可删除。单个构建产物上限为 1 GiB，服务端采用流式写入存储并计算 SHA-256，不将整个文件读入内存。部署反向代理或网关时需同步放宽请求体大小和超时限制。只填写后执行脚本的版本没有产物，发布时跳过解压、上传、校验与安装，直接在目标机 `deploy_path` 下执行脚本（该目录不存在时会先创建）。

### 归档支持格式

压缩包产物仅接受以下扩展名：`zip`、`jar`、`war`、`tar`、`tar.gz`、`tgz`、`tar.bz2`、`tbz2`、`tar.xz`、`txz`、`tar.zst`、`zst`。其他压缩格式（如 `7z`、`rar`、`iso`、`cab`）在创建版本时直接拒绝。创建版本时会对压缩包做一次只读试解压，拒绝损坏文件、绝对路径、`..` 越界路径、符号链接与硬链接，并限制解压总大小（2 GiB）与条目数（100000）。

### 发布行为

- `auto` 软件创建版本成功后，自动向该软件当前关联的全部服务器发布，发布失败不影响版本创建结果。
- `manual` 软件创建版本后不自动发布，需在版本列表点击“发布”并选择服务器；两种模式均可手动重新发布。
- 同一软件在同一台服务器上同时只允许一个进行中的发布，冲突的目标标记失败，同批次其他目标不受影响。
- 归档在云端解压一次，经 SFTP 上传到目标机 `deploy_path` 下的临时目录，校验 SHA-256 后合并覆盖安装，不删除已有文件，不在目标机解压；归档内相对路径直接映射到 `deploy_path`。
- 二进制产物安装为 `deploy_path/<原始文件名>` 并设置 `0755` 权限；安装后在 `deploy_path` 下执行后置脚本，失败或超时（300 秒）视为该目标失败，不回滚。仅脚本版本没有安装步骤，确保 `deploy_path` 存在后直接执行脚本。
- 失败的目标需由用户重新手动发布到该服务器；服务重启时未结束的发布记录会被标记为失败。
- 服务器需要有可用凭据。首次发布时自动记录主机指纹（TOFU），指纹变化时中止发布，可重置主机指纹后重新信任。远端需提供 `sha256sum` 与 `find` 命令。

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

## 正式包打包

后端（产物为 `server/target/release/mango-relayer`，Windows 为 `mango-relayer.exe`，数据库迁移已编译进二进制，运行时按当前目录读取 `.env`）：

```sh
cd server
cargo build --release
```

桌面端（先在 `.env` 中将 `VITE_CLOUD_API_BASE_URL` 配置为生产 HTTPS 地址，打包时会自动执行 `npm run build`，安装包输出到 `desktop/src-tauri/target/release/bundle/`）：

```sh
cd desktop
npm install
npm run tauri build
```

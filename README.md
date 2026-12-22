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
- `MANGO_RELAYER_CORS_ORIGINS`：允许的客户端来源，逗号分隔

## API

- `GET /health`：健康检查
- `POST /api/v1/auth/login`：单账号登录，签发有效期 7200 秒的 Bearer JWT
- `GET /api/v1/servers`：受鉴权保护的服务器元数据列表，不返回任何凭据值
- `GET /api/v1/software`：受鉴权保护的软件列表
- `POST /api/v1/software`：新建软件
- `GET /api/v1/software/{id}`：软件详情
- `PATCH /api/v1/software/{id}`：部分更新软件

除健康检查与登录外，请求需携带 `Authorization: Bearer <token>`。

## 桌面端

基于 Tauri 2 的桌面应用位于 `desktop/`，通过 HTTPS JSON 接口调用云端 API。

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

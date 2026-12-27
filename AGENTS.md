# AGENTS.md

## 仓库结构

- `server/`：Rust + Axum + sqlx + PostgreSQL 云端 API，入口 `server/src/main.rs`，路由表在 `server/src/app.rs`。
- `desktop/`：Tauri 2 + Vue 3 + TypeScript 桌面端，Rust 壳在 `desktop/src-tauri/`。
- `openspec/`：规格驱动开发文档，行为变更同步更新 `openspec/specs/`；进行中的变更在 `openspec/changes/`。

## 常用命令

均在对应子目录执行（服务端按当前工作目录读取 `.env`）：

```sh
# 后端
cd server
cargo run --bin hash_password -- "你的密码"   # 生成密码 BCrypt 哈希
cargo run
cargo check

# 桌面端
cd desktop
npm install
npm run build          # vue-tsc --noEmit && vite build（唯一类型检查）
npm run dev            # Vite 固定 127.0.0.1:1420 strictPort
npm run tauri dev
npm run tauri build
```

- 无测试、lint、format 配置；验证以 `cargo check`/`cargo build` 和 `npm run build` 为准。
- 已存在 `desktop/dist/`，属于构建产物（已在 `.gitignore` 中）。
- 提交信息使用中文，如 `feat:`/`fix:` 前缀。

## 后端要点

- 启动前必须配置 `server/.env` 中的 `DATABASE_URL`、`MANGO_RELAYER_AUTH_PASSWORD_HASH`（含 `$` 需单引号包裹）、`MANGO_RELAYER_JWT_SECRET`（≥32 字节）、`MANGO_RELAYER_CREDENTIAL_KEY`（Base64 32 字节）、`MANGO_RELAYER_ARTIFACT_DIR`（自动创建并校验可写），缺失或非法直接拒绝启动。
- 启动时自动执行 `sqlx::migrate!("./migrations")` 并调用 `releases::service::recover_interrupted` 将未结束发布标记失败；新增迁移使用递增编号 SQL 文件，不改旧迁移。
- 模块按领域划分（`servers`/`software`/`versions`/`releases`/`auth`，各含 `routes/service/repository/dto`）。
- 除 `/health` 和 `/api/v1/auth/login` 外，`/api/v1/*` 均经 JWT 中间件；上传版本路由调用 `DefaultBodyLimit::disable()`，不要随意恢复 Axum 默认 2MB 限制。
- 发布不是外部任务队列：`create_release` 在进程内 spawn 任务，经 `releases/executor.rs` 用 SFTP 上传并在远端执行脚本；并发、超时、分块等常量集中在 `server/src/limits.rs`。
- 产物流式写入并计算 SHA-256，归档安全校验在 `server/src/archive/`；服务器凭据用 AES-256-GCM 加密，密文与主机指纹在 `servers/credential.rs`、`releases/ssh.rs`。

## 桌面端要点

- 所有 API 调用集中在 `desktop/src/api/client.ts`，类型在 `src/api/types.ts`；未使用 vue-router，页面切换/面包屑通过 `App.vue` 与 `src/breadcrumb.ts` 实现。
- 访问令牌只能通过 `src-tauri/src/lib.rs` 的 `store_access_token`/`load_access_token`/`clear_access_token` 存系统凭据库，禁止写入 localStorage/sessionStorage。
- `VITE_CLOUD_API_BASE_URL` 在 `client.ts` 中校验：生产必须 HTTPS，仅 `import.meta.env.DEV` 下允许本机 HTTP。
- 窗口无系统装饰（`decorations: false`），改动布局时需保留自定义标题栏/拖拽区域。

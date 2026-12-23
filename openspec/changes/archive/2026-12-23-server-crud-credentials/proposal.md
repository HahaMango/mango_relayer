## Why

当前服务器只有只读列表，元数据只能通过手工方式预置，也没有可靠的位置保存 SSH 访问凭据，无法支撑后续的连接测试和自动部署。同时现有更新接口使用 PATCH 部分更新，创建与更新校验口径不一致；后续云端 relayer 需要持有服务器凭据才能执行部署，需要一套明确的加密托管与永不回传规则。

## What Changes

- `servers` 新增完整增删查改：`GET /api/v1/servers`、`GET /api/v1/servers/{id}`、`POST /api/v1/servers`、`POST /api/v1/servers/{id}`（全量更新）、`DELETE /api/v1/servers/{id}`。
- 服务器访问凭据（SSH 密码或私钥 + 可选口令）由服务端保管：使用外部主密钥进行 AES-256-GCM 加密后存入 PostgreSQL，API 只写不读，响应仅返回是否已配置凭据及更新时间。
- 新建服务器必须提供与 `auth_type` 匹配的凭据；更新时省略凭据字段表示保留原密文，传入表示整体替换，切换认证方式必须同时提供新凭据。
- 删除仍被任意软件引用的服务器返回 `409 conflict`，需先解除关联。
- 服务器更新接口直接采用 `POST /api/v1/servers/{id}` 全量更新，不提供 PATCH。
- **BREAKING**：软件更新接口由 `PATCH /api/v1/software/{id}` 改为 `POST /api/v1/software/{id}` 全量更新，请求体与创建保持一致，不再接受部分字段。
- 桌面端新增服务器管理界面：列表、新建、编辑、删除确认，凭据输入永不回填；桌面端软件更新改用新的 POST 全量更新接口。

## Capabilities

### New Capabilities

- `server-credentials`: 服务器访问凭据的加密持久化、外置主密钥配置、只写不读的更新语义与密文删除。

### Modified Capabilities

- `server-directory`: 服务器元数据从只读列表扩展为完整增删查改、被引用删除保护，以及响应中的凭据状态字段。
- `software-library`: 软件更新接口由 PATCH 部分更新改为 POST 全量更新，创建与更新共用请求结构与校验。

## Impact

- `server/`: 新增迁移为 `servers` 增加凭据密文相关列；`servers` 模块补齐 routes/service/repository/dto 与加密模块；`software` 模块更新接口与 DTO；`app.rs` 路由与 CORS 方法（去掉 PATCH、增加 DELETE）；`config.rs` 增加主密钥环境变量校验；`.env.example` 与 README API 说明更新。
- `desktop/`: 新增服务器列表页与新建/编辑表单；`api/client.ts`、`api/types.ts` 增加服务器 CRUD 与全量更新类型，软件更新改为 POST 并移除 `SoftwarePatch`。
- 依赖：服务端新增对称加密 crate；部署时需提供主密钥环境变量，缺失则服务启动失败。

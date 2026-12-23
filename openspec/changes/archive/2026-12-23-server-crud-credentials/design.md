## Context

当前系统由 Axum + PostgreSQL 服务端和 Tauri 2 + Vue 桌面端组成，桌面端通过 HTTPS + Bearer JWT 调用云端的 `/api/v1` 接口。`servers` 表已有名称、地址、端口、登录用户、环境和认证方式列，但只实现了只读列表，且规范要求任何接口都不返回凭据。`software` 已实现创建、列表、详情和 PATCH 部分更新；桌面端软件表单实际提交的是完整的 `SoftwareInput`。

产品规划中的部署由云端 relayer 执行，因此服务器凭据必须由服务端持有；桌面端与云端的连接已强制 HTTPS，认证已使用 JWT，现有 `AppError` 已包含 `Conflict` 和 `Validation`。桌面端现有操作系统 keyring 仅用于保存登录 token，不用于服务器凭据。

## Goals / Non-Goals

**Goals:**

- 服务端提供服务器完整增删查改，元数据与凭据写入保持事务一致。
- 凭据使用外置主密钥加密后存入 PostgreSQL，API 只写不读，不通过日志、错误或响应泄露。
- 新建服务器必须带凭据；更新为全量元数据更新并保留凭据的只写更新语义。
- 软件更新改为 POST 全量更新，创建与更新共用请求结构和校验。
- 桌面端提供服务器管理界面，软件编辑适配全量更新。

**Non-Goals:**

- SSH 连通性测试接口与真实部署执行（后续复用凭据解密能力实现）。
- 主密钥轮换工具或密钥托管服务（仅预留 `credential_key_version` 列）。
- 给 `software_servers` 补充数据库物理外键。
- 修改登录、JWT 或桌面端 token 存储机制。

## Decisions

### 凭据密文存储模型

在 `servers` 上新增可空列：`credential_ciphertext BYTEA`、`credential_nonce BYTEA`、`credential_key_version SMALLINT`、`credential_updated_at TIMESTAMP`。现有行的这些列为 `NULL`，表示未配置凭据；`has_credential` 由 `credential_ciphertext IS NOT NULL` 推导，不单独存布尔列，避免不一致。

两种认证方式都序列化为一个 JSON 载荷后整体加密：`password` 模式为 `{"password":"..."}`，`key` 模式为 `{"private_key":"...","passphrase":null|"..."}`。单块密文比按字段拆列更简单，认证方式与载荷的匹配由 AAD 强制。没有采用“每个字段一列”的方案，因为字段数量随认证方式变化且容易产生半加密状态。

### 加密算法与主密钥

使用 AES-256-GCM，nonce 12 字节每次写入通过系统随机源重新生成。密文格式为 `ciphertext || tag`（由 AEAD 实现产生），AAD 固定为 `server:{id}:{auth_type}`，防止密文行间调换或认证方式与载荷错配。

主密钥通过环境变量 `MANGO_RELAYER_CREDENTIAL_KEY` 提供，为 Base64 编码的 32 字节随机数据；`Config::from_env` 启动时解析并校验长度，缺失或无效则拒绝启动（与 `MANGO_RELAYER_JWT_SECRET` 的处理一致），避免运行时才发现无法加解密。`credential_key_version` 当前固定写入 `1`，预留未来多密钥解密与轮换。不采用数据库内保存密钥或从 JWT 密钥派生密钥，因为数据库备份泄露时两者会同时暴露。

由于 AAD 绑定 `id`，而 `id` 由序列生成：创建时在同一事务中先 `INSERT` 元数据并 `RETURNING id`，再用该 `id` 加密载荷并 `UPDATE` 密文列，最后 `COMMIT`。更新凭据同理，在事务内完成加密与更新。

### 凭据模块隔离

普通列表/详情查询的 SQL 不选取密文列，`ServerRow` 与响应 DTO 不包含任何凭据字段。单独封装凭据加密/解密入口（如 `servers::credential`），仅暴露 `seal`/`open` 与专用数据结构；请求 DTO 中的凭据字段不派生 `Debug`，服务端不打印请求体，错误消息不回显输入值。后续 SSH 测试或部署时通过专用查询读取密文并在内存中解密。

### 凭据更新语义（只写不读）

全量更新针对可读的元数据字段；凭据永不回传，客户端拿不到原值，因此更新请求中凭据字段保持可选：

- 省略 `password` / `private_key` / `passphrase`：保留原密文。
- 传入凭据：整体替换密文并更新 `credential_updated_at`。
- `auth_type` 改变：必须提供与新类型匹配的凭据，否则返回 422。
- 未改 `auth_type` 且不传凭据：保留当前状态；历史预置但未配置凭据的服务器仍允许仅更新元数据，列表中继续显示未配置凭据（新建仍强制要求凭据）。
- `key` 模式更新 `private_key` 时，未提供 `passphrase` 表示新私钥无口令（整体替换，不做局部合并）。

### 服务器 CRUD 与删除保护

路由挂在现有受保护 Router 上：`GET/POST /api/v1/servers`、`GET/POST/DELETE /api/v1/servers/{id}`。更新按需求使用 POST 全量更新而非 PATCH/PUT，与创建共用同一请求结构，字段全部必填：`name`、`host`、`port`、`login_user`、`environment`、`auth_type`，外加凭据字段。校验沿用 `software` 模块风格：文本 trim 后非空并限制长度，端口范围 1–65535，`auth_type` 仅接受 `key`/`password`。

删除时在同一事务内先查询 `software_servers` 是否存在 `server_id = id` 的引用；存在则返回 `409 conflict`，不删除任何数据；不存在则删除该服务器行（密文随行删除）。不新增 `software_servers` 外键，继续保持逻辑外键约定。

### 软件全量更新

移除 `PATCH /api/v1/software/{id}` 与 `UpdateSoftwareRequest`，新增 `POST /api/v1/software/{id}`，请求体复用创建的 `SoftwareInput`-等价结构（`software_key`、`name`、`description`、`deploy_path`、`deploy_mode`、`server_ids` 全部必填，字符串允许为空串的字段仅 `description`/`deploy_path`）。`service::update` 复用创建的校验逻辑，事务内更新记录并整体替换 `software_servers`，唯一标识冲突仍映射为 409。桌面端 `SoftwareForm.vue` 已收集完整输入，只需改 `api.updateSoftware` 的路径方法并移除 `SoftwarePatch`。

由于 `PATCH` 不再被任何接口使用，`app.rs` 的 CORS `allow_methods` 移除 `PATCH` 并加入 `DELETE`。

### 桌面端服务器管理

新增服务器列表与新建/编辑表单视图，可通过现有应用内导航在软件库与服务器之间切换。表单字段与草图一致；认证方式切换时清空并在界面上隐藏另一组凭据输入。凭据输入框永不预填，已配置时显示“已配置，留空保持不变”提示；未配置时显示“未配置”。编辑提交前通过 `GET /api/v1/servers/{id}` 获取完整元数据，再按全量更新提交元数据，凭据仅在用户填写时携带。删除使用确认交互；服务端返回 409 时把“仍被软件引用”的提示展示给用户。

### 规范拆分

将凭据加密与只写语义放入新能力 `server-credentials`；`server-directory` 聚焦元数据 CRUD 与删除保护并补充 `has_credential`、`credential_updated_at` 字段；`software-library` 修改更新接口与场景为全量更新。

## Risks / Trade-offs

- [主密钥丢失或未备份导致已存凭据无法解密] → 部署清单与 `.env.example` 明确其必要性；丢失后可通过更新接口重新录入凭据，元数据不受影响。
- [服务进程被攻破即可解密凭据] → 这是云端执行部署的固有前提；限制日志输出、凭据只写不读、密文列不进入普通查询，缩小暴露面。
- [AAD 绑定 `id` 需要插入后再加密] → 两次写在同一事务内完成，失败整体回滚，不会留下不可解密的半成品。
- [全量更新覆盖并发修改] → 当前单账号使用场景，接受最后写入覆盖；桌面端表单提交前先读取最新详情。
- [历史预置服务器没有凭据] → 列表显示未配置，更新接口允许在保持认证方式时补录凭据；新建强制要求凭据。
- [改成 POST 全量更新破坏既有 PATCH 调用方] → 当前仅有桌面端一个调用方，与客户端同版本发布；规范中标记为 BREAKING。

## Migration Plan

1. 新增迁移为 `servers` 增加 4 个可空凭据列，不改动已有行。
2. 部署前生成 32 字节随机主密钥并配置 `MANGO_RELAYER_CREDENTIAL_KEY`，更新 `.env.example` 与 README。
3. 发布服务端（路由改为 POST 全量更新、补齐服务器 CRUD）与桌面端（服务器管理界面、更新接口适配）同一版本；服务端开工前自动执行迁移。
4. 回滚时代码回退即可，新增列对旧版本透明；已写入的密文保留但旧版本不读取。回滚前需保留主密钥以便再次升级后解密。

## Open Questions

- 无。

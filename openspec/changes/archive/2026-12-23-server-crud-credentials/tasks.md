## 1. 数据库与配置

- [x] 1.1 新增迁移：`servers` 表增加 `credential_ciphertext BYTEA`、`credential_nonce BYTEA`、`credential_key_version SMALLINT`、`credential_updated_at TIMESTAMP` 四个可空列
- [x] 1.2 `server/Cargo.toml` 添加 AES-256-GCM 加密与 Base64 编解码依赖
- [x] 1.3 `config.rs` 读取并校验 `MANGO_RELAYER_CREDENTIAL_KEY`（Base64 解码后必须为 32 字节），无效或缺失时启动失败
- [x] 1.4 更新 `server/.env.example` 与 `README.md`：主密钥变量、服务器 CRUD 与 POST 全量更新接口说明

## 2. 凭据加密模块

- [x] 2.1 新增 `servers::credential`：定义明文载荷结构（password / private_key+passphrase），不派生 `Debug`/`Serialize`
- [x] 2.2 实现 `seal(id, auth_type, payload)`：随机 12 字节 nonce，AAD 为 `server:{id}:{auth_type}`，输出密文、nonce、密钥版本 `1`
- [x] 2.3 实现 `open(...)` 解密入口，仅供后续 SSH/部署调用；普通查询不读取密文列

## 3. 服务器 CRUD API

- [x] 3.1 `servers/dto.rs`：响应 DTO 增加 `has_credential`、`credential_updated_at`、`created_at`、`updated_at`；定义创建/全量更新请求 DTO（凭据字段不派生 `Debug`）
- [x] 3.2 `servers/repository.rs`：实现按 ID 查询、插入并返回 ID、更新元数据与密文、删除、查询软件引用存在性；列表/详情 SQL 不选取密文列
- [x] 3.3 新增 `servers/service.rs`：实现列表、详情、创建（校验必填字段/端口/auth_type/凭据匹配，事务内先插入后加密更新）、全量更新（省略凭据保留、提供则替换、切换 auth_type 必须带新凭据）、删除（被引用返回 409）
- [x] 3.4 `servers/routes.rs` 补齐 `get_server`、`create_server`、`update_server`、`delete_server` 处理器
- [x] 3.5 `app.rs` 注册 `GET/POST /api/v1/servers` 与 `GET/POST/DELETE /api/v1/servers/{id}`；CORS `allow_methods` 移除 `PATCH`、加入 `DELETE`

## 4. 软件全量更新

- [x] 4.1 `software/dto.rs`：移除 `UpdateSoftwareRequest`，创建与更新共用全量请求结构（`software_key`、`name`、`description`、`deploy_path`、`deploy_mode`、`server_ids` 必填，其中 `description`/`deploy_path` 允许空串）
- [x] 4.2 `software/routes.rs` 与 `app.rs`：移除 `update_software` 的 PATCH 路由，改为 `POST /api/v1/software/{id}`
- [x] 4.3 `software/service.rs`：`update` 改为接收全量请求，复用创建校验，事务内更新记录并整体替换 `software_servers`，唯一标识冲突映射为 409

## 5. 桌面端 API 与类型

- [x] 5.1 `api/types.ts`：`Server` 增加 `has_credential`、`credential_updated_at`、`created_at`、`updated_at`；新增 `ServerInput`（含可选凭据字段）；移除 `SoftwarePatch`
- [x] 5.2 `api/client.ts`：新增 `getServer`、`createServer`、`updateServer`（POST 全量）、`deleteServer`；`updateSoftware` 改为 POST 并接收 `SoftwareInput`
- [x] 5.3 `api/client.ts` 处理删除被引用服务器时的 409 错误信息透传

## 6. 桌面端服务器管理界面

- [x] 6.1 新增服务器列表视图：展示名称/地址/登录用户/认证方式/凭据状态，提供新建、编辑、删除入口，空状态提示
- [x] 6.2 新增服务器表单视图：名称、地址、端口、登录用户、环境、认证方式切换；按认证方式显示凭据输入并清空另一组
- [x] 6.3 表单凭据输入永不预填：已配置显示“已配置，留空保持不变”，未配置显示“未配置”；编辑提交前先 `GET /api/v1/servers/{id}`，仅在用户填写凭据时携带凭据字段
- [x] 6.4 删除操作增加确认交互，409 时展示“仍被软件引用，请先解除关联”提示
- [x] 6.5 在应用内导航中接入服务器管理视图，保持与现有界面风格一致

## 7. 验证

- [x] 7.1 `cargo check`（server）与 `cargo check`（desktop src-tauri）、`npm run build`（desktop）通过
- [x] 7.2 手工验证：新建（密码/密钥）、缺凭据 422、列表与详情不含凭据字段、全量更新保留/替换凭据、切换认证方式校验、被引用删除 409、未引用删除成功、软件 POST 全量更新与缺字段 422
- [x] 7.3 `openspec validate server-crud-credentials --strict` 通过

## Why

版本中心草图中的软件库需要云端 API 支持，但当前 Axum 服务仅提供健康检查接口，桌面端也仍是基础框架。建设基于 PostgreSQL 的单账号鉴权 API，可为后续版本发布流程提供首个可用基础。

## What Changes

- 为单账号增加 JWT 登录；访问令牌有效期为 2 小时，过期后客户端需重新登录。
- 增加受鉴权保护的软件列表、新建、详情和更新接口，并使用 PostgreSQL 持久化数据。
- 增加受鉴权保护的服务器列表接口，供软件表单选择部署目标。本次不包含服务器新增、编辑、SSH 测试或实际部署。
- 让 Tauri 桌面端通过 HTTPS 调用云端 Axum API。

## Capabilities

### New Capabilities

- `cloud-authentication`：单账号登录及 JWT 保护的 API 访问。
- `software-library`：软件信息持久化及增删改查接口。
- `server-directory`：用于选择部署目标的只读服务器列表。

### Modified Capabilities

无。

## Impact

- `server/` 中的 Axum 路由与应用状态。
- PostgreSQL 数据结构、迁移和数据库配置。
- `desktop/` 中的 Tauri/Vue API 客户端及软件库界面。
- 云端 HTTPS、数据库连接及 JWT 签名配置。

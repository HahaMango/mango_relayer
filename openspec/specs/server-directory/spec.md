# server-directory

## Purpose

Expose persisted deployment server metadata to authenticated clients without leaking credentials.

## Requirements

### Requirement: 已鉴权客户端可以获取可用服务器列表
API SHALL 提供 `GET /api/v1/servers` 和 `GET /api/v1/servers/{id}`，返回已鉴权客户端可查看的已持久化服务器元数据。元数据 SHALL 包含自增整数 ID、名称、主机地址、端口、登录用户、环境、认证方式、`has_credential`、`credential_updated_at`、`host_key_fingerprint`、`created_at` 和 `updated_at`。`host_key_fingerprint` 为服务端首次成功连接后记录的主机公钥 SHA-256 指纹，尚未连接过时为 `null`。请求不存在的服务器 ID 时 API SHALL 返回未找到响应。

#### Scenario: 获取服务器列表
- **WHEN** 已鉴权客户端请求 `GET /api/v1/servers`
- **THEN** API 返回每台已配置服务器的 ID、名称、主机地址、端口、登录用户、环境、认证方式、凭据是否已配置的标记及主机指纹（如有）

#### Scenario: 读取服务器详情
- **WHEN** 已鉴权客户端请求 `GET /api/v1/servers/{id}` 且该记录存在
- **THEN** API 返回该服务器的完整元数据与凭据状态字段、主机指纹（如有）

#### Scenario: 服务器 ID 不存在
- **WHEN** 已鉴权客户端读取、更新或删除一个不存在的服务器 ID
- **THEN** API 返回未找到响应

#### Scenario: 尚未配置服务器
- **WHEN** 已鉴权客户端请求服务器列表且当前没有任何服务器记录
- **THEN** API 成功响应并返回空列表

### Requirement: 主机指纹可被重置
API SHALL 提供 `POST /api/v1/servers/{id}/host-key/reset`，清除该服务器已记录的主机指纹并返回成功响应；服务器不存在时返回未找到响应。全量更新服务器元数据时 API MUST NOT 修改 `host_key_fingerprint`，主机指纹只能由发布连接首次记录或通过该重置接口清除。

#### Scenario: 重置已记录的主机指纹
- **WHEN** 已鉴权客户端对已记录主机指纹的服务器调用重置接口
- **THEN** API 将该服务器的 `host_key_fingerprint` 置为 `null` 并返回成功，其他元数据与凭据保持不变

#### Scenario: 重置未记录指纹的服务器
- **WHEN** 已鉴权客户端对 `host_key_fingerprint` 为空的服务器调用重置接口
- **THEN** API 返回成功且服务器记录保持不变

#### Scenario: 更新服务器不覆盖主机指纹
- **WHEN** 已鉴权客户端全量更新一台已记录主机指纹的服务器元数据或凭据
- **THEN** 服务器元数据与凭据按请求更新，`host_key_fingerprint` 保持不变

#### Scenario: 重置不存在的服务器
- **WHEN** 已鉴权客户端对不存在的服务器 ID 调用重置接口
- **THEN** API 返回未找到响应

### Requirement: 服务器列表不得暴露凭据
所有服务器相关接口响应 SHALL NOT 返回密码、私钥内容、口令、密文或主密钥，仅可通过 `has_credential` 标识认证凭据是否存在。

#### Scenario: 服务器响应不包含凭据载荷
- **WHEN** 已鉴权客户端获取服务器列表、详情或任何服务器写入接口的响应
- **THEN** 响应中不包含密码、私钥内容或密文，仅包含认证方式与凭据是否已配置的标记

### Requirement: 已鉴权客户端可以新建服务器
API SHALL 提供 `POST /api/v1/servers`，接受名称、主机地址、端口、登录用户、环境、认证方式与匹配的访问凭据，成功时返回 `201` 和已保存的服务器元数据。API SHALL 校验必填文本非空并限制长度、端口在 1–65535 范围内、认证方式为 `key` 或 `password`。

#### Scenario: 新建服务器
- **WHEN** 已鉴权客户端向 `POST /api/v1/servers` 提交有效的元数据和匹配凭据
- **THEN** API 持久化服务器与加密凭据，并返回包含生成 ID 的服务器元数据

#### Scenario: 端口或认证方式无效
- **WHEN** 已鉴权客户端提交超出范围的端口或不在 `key`/`password` 中的认证方式
- **THEN** API 返回校验错误，且不创建服务器记录

#### Scenario: 必填元数据缺失
- **WHEN** 已鉴权客户端新建或更新服务器时名称、主机地址、登录用户或环境为空
- **THEN** API 返回校验错误，且不保存变更

### Requirement: 已鉴权客户端可以全量更新服务器
API SHALL 提供 `POST /api/v1/servers/{id}` 进行全量更新，请求体 SHALL 包含全部必填元数据字段（名称、主机地址、端口、登录用户、环境、认证方式）以及可选的凭据字段。成功时 API SHALL 返回更新后的服务器元数据。不再提供 `PATCH /api/v1/servers/{id}`。

#### Scenario: 全量更新服务器元数据
- **WHEN** 已鉴权客户端向 `POST /api/v1/servers/{id}` 提交有效的完整元数据和凭据字段（可省略）
- **THEN** API 用请求中的元数据整体替换该服务器记录并返回更新后的元数据

#### Scenario: 更新请求缺少必填元数据字段
- **WHEN** 已鉴权客户端向 `POST /api/v1/servers/{id}` 提交缺少任一必填元数据字段的请求
- **THEN** API 返回校验错误，且不修改该服务器记录

### Requirement: 被软件引用的服务器不可删除
API SHALL 提供 `DELETE /api/v1/servers/{id}`。若该服务器被任意软件通过 `software_servers` 引用，API SHALL 返回 `409 conflict` 且不删除元数据、关联或凭据；未被引用时 API SHALL 删除该服务器并返回成功响应。

#### Scenario: 删除未被引用的服务器
- **WHEN** 已鉴权客户端删除一台未被任何软件引用的服务器
- **THEN** API 删除该服务器及其凭据，并返回成功响应

#### Scenario: 删除仍被软件引用的服务器
- **WHEN** 已鉴权客户端删除一台仍被某个软件关联的服务器
- **THEN** API 返回冲突响应，服务器记录、软件关联和凭据均保持不变

#### Scenario: 删除不存在的服务器
- **WHEN** 已鉴权客户端删除一个不存在的服务器 ID
- **THEN** API 返回未找到响应

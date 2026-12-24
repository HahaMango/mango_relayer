## MODIFIED Requirements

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

## ADDED Requirements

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

# server-directory

## Purpose

Expose persisted deployment server metadata to authenticated clients without leaking credentials.

## Requirements

### Requirement: 已鉴权客户端可以获取部署服务器列表
API SHALL 提供 `GET /api/v1/servers`，返回软件编辑器选择部署目标所需的已持久化服务器元数据。服务器 ID SHALL 为自增整数。

#### Scenario: 获取可用服务器列表
- **WHEN** 已鉴权客户端请求 `GET /api/v1/servers`
- **THEN** API 返回每台可用服务器的 ID、名称、主机、端口、登录用户、部署路径、环境和认证类型

#### Scenario: 尚未配置服务器
- **WHEN** 已鉴权客户端请求服务器列表且当前没有服务器记录
- **THEN** API 成功响应并返回空列表

### Requirement: 服务器列表不得暴露凭据
服务器列表响应 SHALL NOT 包含密码、私钥内容、密钥口令或其他认证秘密。

#### Scenario: 服务器列表仅包含凭据类型元数据
- **WHEN** 已鉴权客户端获取服务器列表
- **THEN** 响应可以标识认证类型，但不包含任何凭据秘密值

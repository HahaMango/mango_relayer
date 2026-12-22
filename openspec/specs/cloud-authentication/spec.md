# cloud-authentication

## Purpose

Provide single-account authentication and temporary JWT access tokens for the cloud API, along with client-side handling of expired or rejected tokens.

## Requirements

### Requirement: 单账号登录签发短期访问令牌
API SHALL 验证预先配置的单账号，并签发有效期为两小时的 JWT 访问令牌。本能力 SHALL NOT 提供用户注册或刷新令牌流程。

#### Scenario: 登录成功
- **WHEN** 客户端向 `POST /api/v1/auth/login` 提交有效账号凭据
- **THEN** API 返回 Bearer 访问令牌，过期时间为 7200 秒

#### Scenario: 登录凭据无效
- **WHEN** 客户端向 `POST /api/v1/auth/login` 提交无效凭据
- **THEN** API 返回未授权响应，且不签发令牌

### Requirement: 业务 API 路由要求有效访问令牌
业务路由 SHALL 要求有效且未过期的 JWT Bearer 令牌。健康检查路由和登录路由 SHALL 允许无令牌访问。

#### Scenario: 已鉴权请求
- **WHEN** 客户端携带有效 Bearer 令牌调用受保护路由
- **THEN** API 为已配置的单账号处理该请求

#### Scenario: 令牌缺失、无效或过期
- **WHEN** 客户端调用受保护路由时未携带有效且未过期的 Bearer 令牌
- **THEN** API 返回未授权响应，且不执行请求的操作

### Requirement: 客户端在令牌过期后重新登录
桌面客户端 SHALL 丢弃过期或被拒绝的访问令牌，并要求账号重新登录。客户端 SHALL NOT 尝试静默续期。

#### Scenario: 使用期间令牌过期
- **WHEN** 受保护 API 请求因令牌过期或无效而收到未授权响应
- **THEN** 客户端清除已保存的令牌，并在重试受保护操作前显示登录流程

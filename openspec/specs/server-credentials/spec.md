# server-credentials

## Purpose

Persist deployment server access credentials encrypted at rest with externally supplied master keys, and expose only credential presence metadata through server APIs.

## Requirements

### Requirement: 服务器凭据加密持久化
API SHALL 使用 AES-256-GCM 将服务器访问凭据加密后存入 PostgreSQL，每次写入 SHALL 使用新的 12 字节随机 nonce，并将密文、nonce 与密钥版本一同保存。加密密钥 SHALL 来自独立于数据库的外部主密钥，不得保存在数据库、源码仓库或客户端中。

#### Scenario: 新建服务器时保存凭据
- **WHEN** 已鉴权客户端新建服务器并提交与认证方式匹配的凭据
- **THEN** API 在数据库事务内保存元数据并将加密后的凭据密文、nonce 与密钥版本写入该服务器记录

#### Scenario: 相同凭据两次写入产生不同密文
- **WHEN** 相同明文凭据被两次写入（例如两次更新为相同密码）
- **THEN** 两次生成的 nonce 不同，数据库中的密文也不同

#### Scenario: 密文与服务器记录绑定
- **WHEN** 解密某服务器的凭据
- **THEN** 只有使用该服务器 ID 与认证方式作为附加认证数据才能成功解密，密文被调换到其他记录或其他认证方式时解密失败

### Requirement: 主密钥通过环境变量提供并在启动时校验
服务端 SHALL 从环境变量 `MANGO_RELAYER_CREDENTIAL_KEY` 读取 Base64 编码的 32 字节主密钥。变量缺失、无法解码或长度不是 32 字节时，服务端 SHALL 拒绝启动。

#### Scenario: 主密钥缺失
- **WHEN** 服务端启动时未配置 `MANGO_RELAYER_CREDENTIAL_KEY`
- **THEN** 服务启动失败并给出明确错误

#### Scenario: 主密钥格式无效
- **WHEN** 服务端启动时配置的主密钥不是合法的 Base64 或解码后不是 32 字节
- **THEN** 服务启动失败并给出明确错误

### Requirement: 新建服务器必须提供匹配凭据
新建服务器时 API SHALL 根据 `auth_type` 要求对应凭据：`password` 模式要求非空 `password`，`key` 模式要求非空 `private_key`（`passphrase` 可选）。缺少凭据、提供了与认证方式不匹配的凭据或两种凭据同时提供时 API SHALL 返回校验错误且不创建记录。

#### Scenario: 密码认证缺少密码
- **WHEN** 已鉴权客户端以 `auth_type=password` 新建服务器但未提供 `password`
- **THEN** API 返回校验错误，且不创建服务器记录

#### Scenario: 密钥认证缺少私钥
- **WHEN** 已鉴权客户端以 `auth_type=key` 新建服务器但未提供 `private_key`
- **THEN** API 返回校验错误，且不创建服务器记录

#### Scenario: 提供与认证方式不匹配的凭据
- **WHEN** 已鉴权客户端以 `auth_type=key` 提交 `password`，或同时提交 `password` 与 `private_key`
- **THEN** API 返回校验错误，且不创建服务器记录

### Requirement: 凭据只写不读
任何服务器 API 响应、列表或错误信息 SHALL NOT 返回密码、私钥、口令或密文内容的任何部分。服务器响应 SHALL 仅通过布尔字段 `has_credential` 表示是否已配置凭据，并可返回 `credential_updated_at` 表示凭据最近写入时间。

#### Scenario: 响应不包含凭据值
- **WHEN** 已鉴权客户端读取服务器列表或详情，或收到新建、更新、删除的响应
- **THEN** 响应中不包含 `password`、`private_key`、`passphrase`、密文、nonce 或主密钥信息，仅包含元数据与 `has_credential`

#### Scenario: 已配置凭据的标记
- **WHEN** 已鉴权客户端读取一台已保存凭据的服务器
- **THEN** 响应中的 `has_credential` 为 `true` 且包含最近一次写入凭据的 `credential_updated_at`

### Requirement: 更新服务器时的凭据保留与替换语义
全量更新服务器时，API SHALL 按以下规则处理凭据：请求中省略凭据字段时保留原有密文不变；请求中提供凭据字段时整体替换密文并更新 `credential_updated_at`；`auth_type` 发生变化时必须同时提供与新认证方式匹配的凭据，否则返回校验错误。未提供凭据且认证方式未变时，若该服务器尚无凭据，API SHALL 允许仅更新元数据的请求（历史预置记录可借此补录，新建不适用）。

#### Scenario: 更新元数据不修改凭据
- **WHEN** 已鉴权客户端全量更新服务器元数据但省略 `password`、`private_key`、`passphrase`
- **THEN** 元数据被更新，原有密文与 `credential_updated_at` 保持不变

#### Scenario: 提供新凭据整体替换
- **WHEN** 已鉴权客户端全量更新服务器并提供了与当前认证方式匹配的新凭据
- **THEN** 数据库中的密文被替换为新生成的密文，`credential_updated_at` 被更新

#### Scenario: 切换认证方式未提供新凭据
- **WHEN** 已鉴权客户端把 `auth_type` 从 `key` 改为 `password`（或反向）但未提供匹配的新凭据
- **THEN** API 返回校验错误，且元数据与原有密文都保持不变

#### Scenario: 密钥模式替换私钥时未提供口令
- **WHEN** 认证方式为 `key` 的服务器更新时提供了新的 `private_key` 但未提供 `passphrase`
- **THEN** 新凭据按无口令私钥整体替换原密文，不保留旧口令

### Requirement: 删除服务器同时清除凭据
服务器被删除时，API SHALL 在同一事务中删除该行及其凭据密文。

#### Scenario: 删除已配置凭据的服务器
- **WHEN** 已鉴权客户端删除一台未被软件引用的服务器
- **THEN** 该服务器的元数据与凭据密文一并从数据库中移除

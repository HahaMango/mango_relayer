## MODIFIED Requirements

### Requirement: 软件详情可读取和更新
对于已存在的软件记录，API SHALL 提供 `GET /api/v1/software/{id}` 和 `POST /api/v1/software/{id}`。更新接口 SHALL 采用全量更新：请求体必须包含 `software_key`、`name`、`deploy_mode`、`server_ids` 全部必填字段，以及可省略或为空的 `description`、`deploy_path` 字段；不再提供 `PATCH /api/v1/software/{id}` 部分更新接口。

#### Scenario: 读取软件详情
- **WHEN** 已鉴权客户端请求一个已存在的软件 ID 的详情
- **THEN** API 返回该软件记录及其服务器关联

#### Scenario: 全量更新软件
- **WHEN** 已鉴权客户端向 `POST /api/v1/software/{id}` 提交包含全部必填字段的有效软件数据
- **THEN** API 用请求数据整体替换该软件记录及其服务器关联，并返回更新后的记录

#### Scenario: 更新请求缺少必填字段
- **WHEN** 已鉴权客户端向 `POST /api/v1/software/{id}` 提交缺少 `software_key`、`name`、`deploy_mode` 或 `server_ids` 中任一字段的请求
- **THEN** API 返回校验错误，且现有软件记录及其服务器关联保持不变

#### Scenario: 软件 ID 不存在
- **WHEN** 已鉴权客户端读取或更新一个不存在的软件 ID
- **THEN** API 返回未找到响应

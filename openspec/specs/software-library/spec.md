# software-library

## Purpose

Persist software records in PostgreSQL and expose authenticated list, create, detail, and full-update API operations with validation and version summaries.

## Requirements

### Requirement: 软件记录持久化并归属于单账号
API SHALL 使用 PostgreSQL 持久化软件记录。每条记录 SHALL 包含自增整数 ID、唯一软件标识、名称、说明、部署模式和关联的整数服务器 ID。

#### Scenario: 获取软件列表
- **WHEN** 已鉴权客户端请求 `GET /api/v1/software`
- **THEN** API 返回已持久化的软件记录、关联的服务器 ID 和服务器数量

#### Scenario: 新建软件
- **WHEN** 已鉴权客户端向 `POST /api/v1/software` 提交有效的软件数据
- **THEN** API 持久化该记录，并返回生成的 ID 和已保存字段

#### Scenario: 软件标识重复
- **WHEN** 已鉴权客户端新建或更新软件时使用了其他记录已占用的标识
- **THEN** API 返回冲突响应，并保持现有记录不变

### Requirement: 验证软件字段和服务器关联
API SHALL 要求名称和标识非空，只接受 `auto` 和 `manual` 部署模式，要求至少关联一台服务器，并拒绝关联表中不存在的服务器 ID。软件与服务器的关联使用逻辑外键，不依赖数据库物理外键约束。

#### Scenario: 软件数据无效
- **WHEN** 已鉴权客户端提交缺少必填字段、使用不支持的部署模式、未选择服务器或包含未知服务器 ID 的请求
- **THEN** API 返回校验错误，且不持久化无效数据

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

### Requirement: 软件版本摘要提供空状态
API SHALL 在软件列表和详情中返回基于真实版本记录的版本摘要：`version_count` 为版本数量，`latest_version` 为按版本排序键降序排序的第一条版本号。软件没有版本记录时，API SHALL 返回版本数 `0` 和最新版本 `null`。版本创建或版本删除后，摘要 MUST 随之更新；发布历史不属于本能力范围。

#### Scenario: 软件尚无版本
- **WHEN** 已鉴权客户端列出或读取尚无版本的软件
- **THEN** 软件摘要中的 `version_count` 为 `0`，且 `latest_version` 为 `null`

#### Scenario: 软件存在多个版本
- **WHEN** 已鉴权客户端列出或读取已有 `1.9.0` 和 `1.10.0` 版本的软件
- **THEN** 软件摘要中的 `version_count` 为 `2`，且 `latest_version` 为 `1.10.0`

#### Scenario: 版本变更后摘要更新
- **WHEN** 已鉴权客户端为软件新增版本或删除版本后再次读取该软件
- **THEN** `version_count` 和 `latest_version` 与当前版本记录一致

### Requirement: 部署路径保存校验
软件 `deploy_path` 允许留空保存；非空时 MUST 去除首尾空白后为以 `/` 开头的绝对路径。创建或更新软件的 API 在 `deploy_path` 为非绝对路径时 SHALL 返回校验错误且不保存。发布时服务端 MUST 再次校验 `deploy_path` 非空且为绝对路径，不满足时仅对应目标行失败，详见发布能力。

#### Scenario: 保存绝对路径部署路径
- **WHEN** 客户端创建或更新软件时提交 `deploy_path` 为 `/opt/myapp`
- **THEN** API 校验通过并保存该值

#### Scenario: 拒绝相对路径部署路径
- **WHEN** 客户端创建或更新软件时提交 `deploy_path` 为 `opt/myapp`
- **THEN** API 返回校验错误，软件记录保持不变

#### Scenario: 允许留空部署路径
- **WHEN** 客户端创建或更新软件时 `deploy_path` 为空
- **THEN** API 保存为空值，后续发布该软件时对应目标失败并提示部署路径未配置

### Requirement: 部署模式决定发布触发方式
软件的 `deploy_mode` 决定版本创建后的发布触发方式：`auto` 表示创建版本成功后自动向该软件当前关联的全部服务器创建发布；`manual` 表示创建版本后不自动发布，需要由用户在版本列表进入发布页选择服务器后手动发起。两种模式下均 SHALL 保留手动发布入口。

#### Scenario: 自动模式
- **WHEN** 用户为 `deploy_mode=auto` 的软件创建版本
- **THEN** 版本创建成功后服务端自动发起发布，无需用户点击发布按钮

#### Scenario: 手动模式
- **WHEN** 用户为 `deploy_mode=manual` 的软件创建版本
- **THEN** 不自动发起发布，用户在版本列表点击发布按钮并选择服务器后才开始发布

#### Scenario: 自动模式仍可手动发布
- **WHEN** 用户对 `deploy_mode=auto` 软件的已存在版本点击发布按钮并选择服务器
- **THEN** 桌面端正常进入发布页并发起手动发布

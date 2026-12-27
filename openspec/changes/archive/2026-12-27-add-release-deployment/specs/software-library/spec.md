## ADDED Requirements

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

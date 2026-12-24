## MODIFIED Requirements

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

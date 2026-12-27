# software-versions

## Purpose

Persist software release versions and their artifacts in PostgreSQL and local storage, and expose authenticated list, detail, create, artifact download, and delete endpoints with validation and numeric version ordering.

## Requirements

### Requirement: 版本记录持久化并归属于软件
API SHALL 使用 PostgreSQL 持久化软件版本记录。每条记录 SHALL 包含自增整数 ID、所属软件 ID、版本号、整数排序键、可选的版本说明、可选的后置脚本，以及可选的单个产物元数据（存储后端、存储 key、原始文件名、大小、SHA-256 摘要），以及创建和更新时间。未上传产物的版本其产物元数据字段为空。版本接口 MUST 要求有效鉴权，并始终按所属软件 ID 定位版本。

#### Scenario: 获取软件的版本列表
- **WHEN** 已鉴权客户端请求 `GET /api/v1/software/{software_id}/versions`
- **THEN** API 返回该软件的全部版本记录及其产物元数据，按版本号数值降序排列，不返回内部存储 key

#### Scenario: 新建版本
- **WHEN** 已鉴权客户端向 `POST /api/v1/software/{software_id}/versions` 提交有效的版本号、可选说明，以及产物的文件和/或后置脚本（至少一项）
- **THEN** API 持久化该版本及其提供的产物元数据和后置脚本，并返回 `201` 及已保存字段；未提供的产物字段为 `null`

#### Scenario: 读取版本详情
- **WHEN** 已鉴权客户端请求 `GET /api/v1/software/{software_id}/versions/{version_id}`
- **THEN** API 返回该版本记录及产物元数据

#### Scenario: 软件不存在
- **WHEN** 已鉴权客户端向不存在的软件 ID 提交版本创建请求或请求版本列表
- **THEN** API 返回未找到响应，且不持久化数据

#### Scenario: 版本不属于指定软件
- **WHEN** 已鉴权客户端通过软件 A 的路径读取或删除属于软件 B 的版本 ID
- **THEN** API 返回未找到响应，且不修改该版本

### Requirement: 版本号格式校验与唯一性
API SHALL 要求版本号为单个字符串字段并符合 `x.x.x` 格式：三段十进制整数，每段取值 `0` 到 `999`，不得包含前导零（`0` 本身除外），不得带 `v` 前缀或其他后缀。API SHALL 对版本号去空白后校验长度不超过 64 字符，说明可为空且最长 1024 字符。同一软件下版本号 MUST 唯一。

#### Scenario: 版本号格式无效
- **WHEN** 已鉴权客户端提交 `1.2`、`1.2.3.4`、`1.2.1000`、`01.2.3`、负数或带 `v` 前缀的版本号
- **THEN** API 返回校验错误，且不持久化版本或产物

#### Scenario: 同软件版本号重复
- **WHEN** 已鉴权客户端在同一软件下创建版本且该版本号已被占用
- **THEN** API 返回冲突响应，且不持久化新版本或产物

#### Scenario: 不同软件使用相同版本号
- **WHEN** 已鉴权客户端在两个不同软件下创建相同的版本号
- **THEN** API 均接受并分别持久化两条版本记录

### Requirement: 版本创建后不可变
API SHALL NOT 提供修改版本号、说明或替换产物的接口。版本的版本号、说明和产物在创建后 MUST 保持不变；需要变更时 MUST 删除原版本后重新创建。

#### Scenario: 不提供版本编辑接口
- **WHEN** 已鉴权客户端尝试提交版本号、说明或产物的修改请求
- **THEN** API 不暴露版本更新接口，现有版本记录和产物保持不变

#### Scenario: 修正版本信息需删除重建
- **WHEN** 已鉴权客户端需要修改已有版本的版本号、说明或产物
- **THEN** 只能删除原版本（并清理其产物）后重新创建

### Requirement: 版本按版本号数值排序
API SHALL 在应用层解析合规版本号并计算整数排序键 `major * 1_000_000 + minor * 1_000 + patch`，在创建时持久化。版本列表 MUST 按排序键降序返回，版本摘要中的最新版本 MUST 为排序键最大的版本号。

#### Scenario: 多位数版本号排序
- **WHEN** 同一软件存在 `1.9.0`、`1.10.0`、`2.0.0` 版本
- **THEN** 列表按 `2.0.0`、`1.10.0`、`1.9.0` 顺序返回，最新版本为 `2.0.0`

### Requirement: 产物上传与大小限制
创建版本 API SHALL 接受 multipart 请求，包含 `version`、可选的 `notes`、可选的 `file` 和可选的 `post_script`。`file` 与 `post_script` 至少填写一项，可同时填写。每个版本 MUST 最多关联一个产物，产物大小 MUST 不超过 1 GiB。上传 MUST 以流式方式写入存储并计算 SHA-256，不得将整个文件一次性读入内存。

#### Scenario: 新建版本同时缺少产物和脚本
- **WHEN** 已鉴权客户端创建版本时未提供 `file` 字段且 `post_script` 为空或未提供
- **THEN** API 返回校验错误，且不持久化版本记录

#### Scenario: 仅填写后置脚本
- **WHEN** 已鉴权客户端创建版本时提供非空 `post_script` 且未提供 `file` 字段
- **THEN** API 创建成功且产物相关字段为空，版本可用于仅执行脚本的发布

#### Scenario: 同时提供产物和后置脚本
- **WHEN** 已鉴权客户端创建版本时同时提供 `file` 和非空 `post_script`
- **THEN** API 创建成功并同时持久化产物元数据和后置脚本，发布时先安装产物再执行脚本

#### Scenario: 产物超过大小上限
- **WHEN** 已鉴权客户端上传超过 1 GiB 的产物
- **THEN** API 返回 `413` 响应，不保留已写入的临时产物，且不创建版本记录

### Requirement: 产物下载
API SHALL 提供受鉴权保护的产物下载接口，按版本记录中的存储后端和存储 key 读取对象并以流式响应返回原始内容。响应 MUST 通过 `Content-Disposition` 还原上传时的原始文件名。

#### Scenario: 下载已有产物
- **WHEN** 已鉴权客户端请求 `GET /api/v1/software/{software_id}/versions/{version_id}/artifact`
- **THEN** API 以流式响应返回产物内容，并在响应头中附带原始文件名

#### Scenario: 下载不存在的产物
- **WHEN** 已鉴权客户端请求不存在的版本 ID 的产物，或对应软件不匹配
- **THEN** API 返回未找到响应

#### Scenario: 下载无产物版本
- **WHEN** 已鉴权客户端请求仅填写后置脚本、没有产物的版本产物
- **THEN** API 返回未找到响应

### Requirement: 产物存储可替换并记录后端标识
服务端 SHALL 通过统一存储接口执行产物写入、读取和删除，当前实现 MUST 将产物保存到环境变量 `MANGO_RELAYER_ARTIFACT_DIR` 配置的本地目录。产物存储 key MUST 由服务端生成且不使用客户端原始文件名或版本号拼接。每条版本记录 MUST 保存存储后端标识；下载和删除 MUST 根据记录中的后端标识选择对应存储实现。本地目录不得直接对外暴露。

#### Scenario: 本地保存产物
- **WHEN** 已鉴权客户端上传产物且当前默认后端为 `local`
- **THEN** 产物保存在配置的本地目录内，版本记录中的存储后端为 `local`，存储 key 为服务端生成的不透明标识

#### Scenario: 按记录后端读取和删除
- **WHEN** 版本记录中的存储后端标识为某个已注册实现
- **THEN** 下载和删除操作均通过该后端完成，不依赖全局固定存储目录

#### Scenario: 删除版本清理产物
- **WHEN** 已鉴权客户端删除一个已有版本
- **THEN** API 删除版本记录并调用对应存储后端删除产物；存储对象删除失败不影响版本删除结果

#### Scenario: 删除不存在的版本
- **WHEN** 已鉴权客户端删除不存在的版本 ID
- **THEN** API 返回未找到响应

### Requirement: 归档产物创建时校验
创建版本上传产物时，若产物被识别为归档类型，API MUST 使用服务端 `ArchiveRegistry` 支持的格式白名单进行校验：仅接受 `zip`、`jar`、`war`、`tar`、`tar.gz`、`tgz`、`tar.bz2`、`tbz2`、`tar.xz`、`txz`、`tar.zst`、`zst`。不在白名单中的归档格式 MUST 返回校验错误，不保留已上传产物且不创建版本。白名单归档 MUST 通过服务端只读试解压校验：归档损坏、包含绝对路径或 `..` 越界路径、包含符号链接或硬链接、解压总大小或条目数超过上限时，API SHALL 返回校验错误，删除已落地产物且不创建版本。

#### Scenario: 上传受支持的归档
- **WHEN** 已鉴权客户端上传 `.tar.gz` 归档且其可正常解压、无越界路径与链接、未超过限制
- **THEN** 版本创建成功，产物保留原始归档内容

#### Scenario: 上传不支持的归档格式
- **WHEN** 已鉴权客户端上传 `.7z`、`.rar`、`.iso`、`.cab` 等不在白名单中的归档产物
- **THEN** API 返回校验错误，不创建版本记录，不保留已上传产物

#### Scenario: 归档损坏
- **WHEN** 已鉴权客户端上传扩展名受支持但内容损坏或无法完整读取的归档
- **THEN** API 返回校验错误，不创建版本记录，不保留已上传产物

#### Scenario: 归档包含越界路径或链接
- **WHEN** 已鉴权客户端上传包含绝对路径、`..` 路径段、符号链接或硬链接的归档
- **THEN** API 返回校验错误，不创建版本记录，不保留已上传产物

#### Scenario: 归档解压超出限制
- **WHEN** 已鉴权客户端上传解压后总大小或条目数超过上限的归档
- **THEN** API 返回校验错误，不创建版本记录，不保留已上传产物

#### Scenario: 二进制产物不受归档校验影响
- **WHEN** 已鉴权客户端上传二进制或其他非归档产物且满足原有校验
- **THEN** 版本创建成功，不执行归档解压校验

### Requirement: 存在发布记录的版本不可删除
当版本存在任意发布记录行（无论发布状态）时，API SHALL 拒绝删除该版本并返回冲突响应，版本、产物与发布记录保持不变。从未产生发布记录的版本删除行为保持不变，删除时清理其产物。

#### Scenario: 删除存在发布记录的版本
- **WHEN** 已鉴权客户端删除存在发布记录（进行中或已结束）的版本
- **THEN** API 返回冲突响应，版本记录与产物不被删除

#### Scenario: 删除从未发布的版本
- **WHEN** 已鉴权客户端删除没有任何发布记录的版本
- **THEN** API 删除版本记录并清理产物，返回成功响应

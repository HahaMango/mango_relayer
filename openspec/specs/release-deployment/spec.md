# release-deployment

## Purpose

Persist deployment release records, execute artifact deployment and post-deploy scripts over SSH/SFTP, and expose release APIs and desktop UI progress.

## Requirements

### Requirement: 发布记录单表持久化与批次查询
API SHALL 使用 PostgreSQL 单表 `release_records` 持久化发布记录，每个软件版本发往某台服务器的一次发布尝试占一行，同一次发布动作（一次手动提交或一次自动触发）产生的行共享同一个 `batch_id`。每行 SHALL 包含自增 ID、`batch_id`、软件 ID、版本 ID、服务器 ID、触发方式（`auto` 或 `manual`）、状态（`pending`、`running`、`success`、`failed`）、软件名称、部署路径、服务器名称/主机/端口/登录用户快照、当前步骤、已上传字节、总字节、已完成文件数、总文件数、错误信息、发布过程与远程输出末尾日志以及创建/开始/结束时间。发布过程日志与脚本输出统一追加到该行日志，MUST 仅保留末尾 64 KiB。版本号、产物元数据（名称、类型、大小、SHA-256、存储后端、存储 key）与 `post_script` MUST NOT 在发布记录行中重复保存，查询与执行时按 `version_id` 关联不可变的软件版本记录获取。存在任意发布记录行的版本 MUST NOT 被删除。批次整体状态 SHALL 由该 `batch_id` 下各行的状态聚合计算：存在 `pending` 或 `running` 行为进行中，全部 `success` 为 `success`，全部 `failed` 为 `failed`，既有成功又有失败为 `partial`，不单独持久化。

#### Scenario: 查询发布批次列表
- **WHEN** 已鉴权客户端请求 `GET /api/v1/releases`，可携带 `software_id`、`version_id`、`status` 过滤参数
- **THEN** API 按 `batch_id` 分组并按创建时间倒序返回发布批次，每个批次包含聚合后的整体状态与服务器摘要

#### Scenario: 查询发布批次详情
- **WHEN** 已鉴权客户端请求 `GET /api/v1/releases/{batch_id}` 且该批次存在
- **THEN** API 返回该批次的聚合整体状态以及该 `batch_id` 下每行对应的服务器、状态、当前步骤、进度、错误信息和日志末尾

#### Scenario: 发布批次不存在
- **WHEN** 已鉴权客户端请求不存在的 `batch_id`
- **THEN** API 返回未找到响应

#### Scenario: 未鉴权访问发布接口
- **WHEN** 客户端未携带有效令牌访问任意发布接口
- **THEN** API 拒绝请求且不返回发布数据

#### Scenario: 响应不包含敏感信息
- **WHEN** 已鉴权客户端获取任意发布记录
- **THEN** 响应中不包含 SSH 密码、私钥、口令或凭据密文

#### Scenario: 发布详情包含版本产物信息
- **WHEN** 已鉴权客户端获取发布时间超过版本创建时间且版本未变更的批次详情
- **THEN** API 返回该版本当前的版本号、产物元数据与 `post_script`，与发布执行时使用的值一致

#### Scenario: 发布过程日志仅保留末尾
- **WHEN** 某目标的发布过程日志与脚本输出累计超过 64 KiB
- **THEN** 该行日志只保留最新的末尾 64 KiB，早期内容被丢弃，查询详情返回该末尾内容

#### Scenario: 发布记录保留快照
- **WHEN** 发布创建后软件被修改或服务器元数据被修改
- **THEN** 已有发布记录行中的软件名称、部署路径与服务器信息保持创建时快照不变

#### Scenario: 有发布记录的版本不可删除
- **WHEN** 已鉴权客户端尝试删除存在任意发布记录行的版本
- **THEN** API 返回冲突响应，版本、产物与发布记录保持不变

### Requirement: 手动创建发布
API SHALL 提供 `POST /api/v1/software/{software_id}/versions/{version_id}/releases`，请求体 SHALL 包含非空的 `server_ids`。服务器 ID 必须全部属于该软件当前关联的服务器；软件、版本不匹配或服务器不在关联列表时 API SHALL 返回校验或未找到错误且不创建发布记录。一次成功请求生成一个 `batch_id`，并为每个选中的服务器写入一行 `trigger` 为 `manual` 的记录。

#### Scenario: 手动发布到选中的服务器
- **WHEN** 已鉴权客户端为某软件的版本提交其关联服务器中的非空子集
- **THEN** API 以同一新 `batch_id` 为每台选中服务器创建一行 `trigger` 为 `manual`、状态为 `pending` 的记录，返回 `201` 和该批次详情，并开始异步执行

#### Scenario: 服务器未关联该软件
- **WHEN** 已鉴权客户端提交的 `server_ids` 包含不属于该软件的服务器 ID
- **THEN** API 返回校验错误，且不创建任何发布记录

#### Scenario: 服务器列表为空
- **WHEN** 已鉴权客户端提交空的 `server_ids`
- **THEN** API 返回校验错误，且不创建发布记录

#### Scenario: 版本不属于软件
- **WHEN** 已鉴权客户端通过软件 A 的路径发布属于软件 B 的版本
- **THEN** API 返回未找到响应

#### Scenario: 服务器缺少可用凭据
- **WHEN** 选中的服务器没有已保存的凭据
- **THEN** 该服务器对应的记录行标记为失败并说明凭据缺失，同批次其他行不受影响

### Requirement: 自动发布触发
当软件 `deploy_mode` 为 `auto` 时，创建版本成功后服务端 SHALL 生成新的 `batch_id`，异步为该软件当前关联的全部服务器各写入一行 `trigger` 为 `auto` 的发布记录。自动发布的创建或执行失败 MUST NOT 影响版本创建的成功响应；单台服务器的冲突或失败不影响同批次其他行执行。

#### Scenario: 自动模式创建版本
- **WHEN** 已鉴权客户端为 `deploy_mode=auto` 的软件成功创建版本
- **THEN** 服务端自动创建发往全部关联服务器的同批次发布记录，客户端可通过发布列表或详情查询其状态

#### Scenario: 手动模式创建版本
- **WHEN** 已鉴权客户端为 `deploy_mode=manual` 的软件成功创建版本
- **THEN** 服务端不自动创建发布记录

#### Scenario: 自动发布失败不影响版本创建
- **WHEN** `auto` 软件创建版本后自动发布的服务器全部失败
- **THEN** 版本仍然创建成功且可下载，失败仅体现在发布记录中

#### Scenario: 手动模式与自动模式均可手动发布
- **WHEN** 已鉴权客户端对 `auto` 或 `manual` 软件的任意已存在版本发起手动发布
- **THEN** API 均按手动发布流程创建新批次发布记录

### Requirement: 同软件同服务器发布互斥
`release_records` 中同一软件在同一台服务器上同时 MUST 最多存在一行 `pending` 或 `running` 状态的记录，由数据库部分唯一索引保证。创建发布时命中冲突的服务器对应行 SHALL 标记为 `failed` 并说明已有进行中的发布，同批次其余行 MUST 正常进入执行。

#### Scenario: 并发发布到同一服务器被拦截
- **WHEN** 软件已有发往服务器 A 的进行中发布记录时又创建包含服务器 A 的新批次
- **THEN** 新批次中服务器 A 对应的行标记为失败并写明原因，新批次中其他服务器正常执行

#### Scenario: 不同软件可同时发布到同一服务器
- **WHEN** 两个不同软件同时向同一台服务器创建发布
- **THEN** 两个批次均正常执行，不触发互斥

#### Scenario: 进行中的记录结束后可再次发布
- **WHEN** 某软件在某服务器上的记录进入 `success` 或 `failed` 终态后再次创建发布
- **THEN** 新记录正常进入执行

### Requirement: 服务端准备发布产物
执行发布前，服务端 MUST 在 `MANGO_RELAYER_ARTIFACT_DIR` 下的独立工作目录中准备待部署内容：归档产物使用 `ArchiveRegistry` 解压一次并产出文件清单（相对路径、大小、权限、SHA-256），供该 `batch_id` 下全部记录行复用；二进制或其他非归档产物视为单个文件清单。工作目录 MUST 在批次全部行进入终态后清理；归档解压失败时该批次全部行标记为失败并记录原因。版本没有产物（仅填写后置脚本）时 SHALL 跳过准备、上传、校验与安装步骤，静默成功即可；既有产物又有脚本时先安装产物再执行脚本。

#### Scenario: 归档只解压一次
- **WHEN** 一个包含多台服务器记录的批次对应的产物是受支持的归档
- **THEN** 服务端只解压一次并让同批次各行复用同一份文件清单进行传输

#### Scenario: 二进制产物直接传输
- **WHEN** 发布对应的产物类型为二进制或其他非归档
- **THEN** 服务端不执行解压，按单个文件上传并在安装时使用原始文件名

#### Scenario: 旧版本不支持的归档格式
- **WHEN** 发布对应的历史版本产物为不支持的归档格式或归档无法解压
- **THEN** 该批次全部记录行标记为失败并记录明确原因

#### Scenario: 发布工作目录清理
- **WHEN** 批次的全部记录行进入终态
- **THEN** 服务端删除该批次在云端创建的解压工作目录

### Requirement: 通过 SSH 与 SFTP 推送并安装
服务端 SHALL 使用服务器保存的 SSH 凭据连接目标机，并通过 SFTP 将待部署内容上传到 `deploy_path` 下的临时目录，校验每个文件的 SHA-256 后合并覆盖安装到 `deploy_path`。安装 MUST 保留归档中的目录结构与文件权限、不删除 `deploy_path` 中本次产物之外的文件、不得在目标机解压归档。归档内相对路径 MUST 直接映射到 `deploy_path` 下，MUST NOT 剥离或添加顶层目录（归档内 `myapp/bin/run` 安装为 `<deploy_path>/myapp/bin/run`）。`deploy_path` MUST 为以 `/` 开头的绝对路径；软件保存时非空即校验绝对路径，留空允许保存。发布时 `deploy_path` 为空或非绝对路径的行 SHALL 直接标记为 `failed`、记录原因且不建立 SSH 连接，同批次其他行不受影响。二进制产物 MUST 安装为 `deploy_path/<原始文件名>` 并设置可执行权限。每行记录的步骤 SHALL 按 `pending`、`connecting`、`preparing`、`uploading`、`verifying`、`installing`、`running_script`、`success`/`failed` 推进。

#### Scenario: 归档安装到部署路径
- **WHEN** 归档产物成功上传并通过校验，`deploy_path` 为 `/home/test`
- **THEN** 归档内解压出的目录和文件按原结构合并覆盖到 `/home/test` 下，已有且归档中不存在的文件保持不变

#### Scenario: 归档顶层目录原样保留
- **WHEN** 归档包含 `myapp/bin/run`，`deploy_path` 为 `/home/test`
- **THEN** 文件安装为 `/home/test/myapp/bin/run`，不剥离也不新增顶层目录

#### Scenario: 部署路径为空
- **WHEN** 软件未配置 `deploy_path` 时发起发布
- **THEN** 该目标对应的记录行标记为 `failed` 并说明部署路径未配置，不建立 SSH 连接，同批次其他行不受影响

#### Scenario: 部署路径非绝对路径
- **WHEN** 软件历史数据或数据库中的 `deploy_path` 为不以 `/` 开头的相对路径时发起发布
- **THEN** 该目标对应的记录行标记为 `failed` 并说明部署路径必须为绝对路径，不建立 SSH 连接，同批次其他行不受影响

#### Scenario: 二进制安装到部署路径
- **WHEN** 二进制产物成功上传并通过校验，`deploy_path` 为 `/home/test`
- **THEN** 文件安装为 `/home/test/<原始文件名>` 并具有可执行权限

#### Scenario: 校验失败不安装
- **WHEN** 上传到目标机临时目录的文件 SHA-256 与清单不一致
- **THEN** 该记录行标记为失败，不将文件移入 `deploy_path`

#### Scenario: 目标机临时目录清理
- **WHEN** 安装完成或失败后连接仍可用
- **THEN** 服务端删除目标机上本次记录行创建的临时目录

#### Scenario: 部署路径不存在
- **WHEN** 目标机上 `deploy_path` 尚不存在
- **THEN** 服务端创建该目录后继续上传与安装

#### Scenario: 上传进度可查询
- **WHEN** 记录行处于 `uploading` 步骤
- **THEN** 发布批次详情返回该行的已上传字节、总字节、已完成文件数、总文件数以及按字节计算的百分比

### Requirement: 后置脚本执行
安装完成后（版本无产物时跳过安装），若版本快照中的 `post_script` 非空，服务端 SHALL 在目标机 `deploy_path` 下通过 shell 执行该脚本（目录不存在时先创建），并将标准输出与标准错误追加到该行末尾日志（与过程日志共享 64 KiB 上限）。脚本非零退出、超过超时时间或执行连接中断时，该记录行 MUST 标记为 `failed` 并记录原因；脚本失败不触发回滚。`post_script` 为空时该记录行直接进入成功状态。

#### Scenario: 仅脚本版本发布
- **WHEN** 版本只有 `post_script` 没有产物且发布到配置了绝对 `deploy_path` 的服务器
- **THEN** 服务端不执行产物准备、上传、校验和安装，确保 `deploy_path` 存在后执行脚本，成功时记录行标记为 `success`

#### Scenario: 脚本成功
- **WHEN** 文件安装完成且 `post_script` 在 `deploy_path` 下执行返回 0
- **THEN** 该记录行标记为 `success`，发布详情可查看脚本输出末尾

#### Scenario: 脚本返回非零
- **WHEN** `post_script` 执行返回非零退出码
- **THEN** 该记录行标记为 `failed`，保留已安装文件，错误信息记录退出码及输出末尾

#### Scenario: 脚本执行超时
- **WHEN** `post_script` 执行超过超时时间
- **THEN** 服务端终止该行执行并标记为失败，错误信息说明超时

#### Scenario: 无后置脚本
- **WHEN** 版本未填写 `post_script` 且文件安装完成
- **THEN** 该记录行直接标记为 `success`

### Requirement: 主机指纹校验
服务端连接目标机时 MUST 校验 SSH 主机公钥的 SHA-256 指纹。服务器未记录指纹时 SHALL 在首次成功认证后保存该指纹（TOFU）；已记录指纹与本次握手不一致时 MUST 在发送任何凭据前中止该记录行并报告主机指纹不匹配。服务器已经保存的指纹 MUST NOT 因指纹变化被自动覆盖。

#### Scenario: 首次连接记录指纹
- **WHEN** 服务器 `host_key_fingerprint` 为空且首次发布认证成功
- **THEN** 服务端保存本次握手的主机指纹并在后续服务器响应中返回

#### Scenario: 指纹变化中止发布
- **WHEN** 服务器已记录指纹但本次握手返回不同指纹
- **THEN** 该记录行标记为失败并说明主机指纹不匹配，不发送凭据、不修改已保存指纹

#### Scenario: 重置后重新信任
- **WHEN** 客户端清除服务器主机指纹后再次发布
- **THEN** 下一次成功认证时重新记录新的主机指纹

### Requirement: 发布状态聚合与中断恢复
批次整体状态 SHALL 由该 `batch_id` 下全部记录行的状态实时聚合：全部成功为 `success`，全部失败为 `failed`，部分成功部分失败为 `partial`，存在 `pending` 或 `running` 行为进行中。服务端启动时 MUST 将数据库中处于 `pending` 或 `running` 的发布记录行标记为 `failed` 并记录中断原因，所属批次随之聚合为终态。

#### Scenario: 部分目标失败
- **WHEN** 一个批次的若干记录行成功而其余记录行失败
- **THEN** 该批次整体状态为 `partial`，详情中逐行显示成功或失败

#### Scenario: 全部目标失败
- **WHEN** 一个批次的全部记录行均失败
- **THEN** 该批次整体状态为 `failed`

#### Scenario: 服务重启中断发布
- **WHEN** 服务端在存在进行中发布记录时重启并完成启动
- **THEN** 这些未结束的记录行被标记为 `failed`，错误信息说明服务重启导致中断

### Requirement: 桌面端发布界面与进度轮询
桌面端 SHALL 在版本列表为每个版本提供“发布”按钮进入发布页；发布页展示版本信息与所属软件关联的服务器多选，提交后展示本次批次发布详情。发布详情页 MUST 按约 1 秒间隔轮询发布批次详情接口，展示整体状态、每台目标的步骤、上传进度、错误与日志末尾，并在全部目标进入终态后停止轮询。桌面端 SHALL 提供发布记录列表与详情入口；服务器编辑页 SHALL 展示主机指纹并提供重置入口。

#### Scenario: 从版本列表发起手动发布
- **WHEN** 用户在版本列表点击某版本的“发布”按钮，在发布页勾选服务器并提交
- **THEN** 桌面端调用手动发布接口并进入发布详情页展示执行进度

#### Scenario: 自动发布结果可见
- **WHEN** `auto` 软件创建版本后服务端自动创建发布批次
- **THEN** 用户可在版本列表对应的发布记录或发布记录页看到该批次及其状态

#### Scenario: 发布进行中的进度刷新
- **WHEN** 发布详情页存在 `pending` 或 `running` 的目标行
- **THEN** 页面周期性刷新并更新每台目标的当前步骤、上传字节/文件数与整体状态

#### Scenario: 发布结束后停止轮询
- **WHEN** 发布详情中所有目标均进入 `success` 或 `failed`
- **THEN** 页面停止轮询并展示最终状态

#### Scenario: 重置主机指纹
- **WHEN** 用户在服务器编辑页点击重置主机指纹并确认
- **THEN** 桌面端调用重置接口，该服务器的 `host_key_fingerprint` 变为空

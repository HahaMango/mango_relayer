## 1. 依赖与配置

- [x] 1.1 在 `server/Cargo.toml` 增加 axum `multipart` feature、异步 trait、UUID、SHA-256 及 tokio 文件/IO 相关依赖
- [x] 1.2 在 `server/src/config.rs` 增加必需的 `MANGO_RELAYER_ARTIFACT_DIR` 配置，并在启动时校验目录可用
- [x] 1.3 更新 `server/.env.example` 和 `README.md`，补充产物目录配置、版本 API 与产物上传限制说明

## 2. 数据库迁移

- [x] 2.1 新增 `server/migrations/0003_software_versions.sql`，创建 `software_versions` 表、唯一约束和 `(software_id, sort_key DESC)` 索引

## 3. 产物存储抽象

- [x] 3.1 新增产物存储接口，定义 `kind`、流式写入、流式读取和删除能力
- [x] 3.2 实现 `LocalStorage`：按根目录解析安全 key、先写临时文件再重命名、限制路径不越出根目录
- [x] 3.3 新增存储注册表和默认后端配置，将其注入 `AppState`

## 4. 版本领域与 API

- [x] 4.1 新增 `server/src/versions/` 模块的 dto、repository、service、routes，并注册到应用路由
- [x] 4.2 实现版本号 `x.x.x` 校验、`notes` 长度校验、前导零拒绝及 `sort_key` 计算
- [x] 4.3 实现版本列表、详情、创建和删除，按 `(software_id, version_id)` 校验归属并映射冲突/未找到错误；不提供版本更新接口
- [x] 4.4 实现 multipart 解析与流式上传：1 GiB 限制、SHA-256 计算、413 错误和失败补偿删除
- [x] 4.5 实现受鉴权保护的产物流式下载，设置原始文件名与内容长度响应头

## 5. 软件摘要聚合

- [x] 5.1 修改软件查询聚合真实 `version_count` 与按 `sort_key DESC` 取得的 `latest_version`
- [x] 5.2 确认版本新增、删除后软件列表和详情摘要同步变化

## 6. 桌面端 API 客户端

- [x] 6.1 扩展 `desktop/src/api/types.ts`，增加版本记录、版本输入和产物元数据字段
- [x] 6.2 修改 `desktop/src/api/client.ts`，支持 `FormData` multipart 请求并新增版本列表、详情、创建、删除和产物下载方法

## 7. 桌面端界面

- [x] 7.1 新增版本列表组件，展示版本号、说明、产物信息和时间，支持刷新、下载和删除确认，不提供编辑入口
- [x] 7.2 新增版本表单组件，仅用于新建版本（版本号、可选说明、必填产物），包含 1 GiB 客户端提示和错误展示
- [x] 7.3 在 `desktop/src/App.vue` 增加版本相关视图与选中软件状态，调整软件卡片点击进入版本列表、编辑按钮单独进入软件表单
- [x] 7.4 启用“版本”菜单中的版本列表、新建版本和查看最新版本入口，未选择软件时提示先选择软件

## 8. 验证

- [x] 8.1 运行服务端编译检查并确认迁移可自动执行
- [x] 8.2 手工验证版本创建、列表排序、下载、删除及超限拒绝
- [x] 8.3 运行桌面端构建并验证版本列表、表单、上传、下载和删除交互

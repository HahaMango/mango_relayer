# Mango Relayer

基于 Axum 构建的轻量级 Rust 后端服务。

## 运行后端

```sh
cd server
cp .env.example .env
cargo run
```

服务默认监听 `127.0.0.1:8080`。可通过 `MANGO_RELAYER_ADDR` 配置监听地址，
并通过 `RUST_LOG` 配置日志级别。

## 桌面端

基于 Tauri 2 的桌面应用位于 `desktop/`，与 `server/` 中的 Axum 服务相互独立。

```sh
cd desktop
npm install
npm run tauri dev
```

运行 `npm run build` 可构建前端；运行 `npm run tauri build` 可打包桌面应用。
使用 Tauri 前需安装对应平台的构建依赖，详见
[Tauri 环境准备指南](https://v2.tauri.app/start/prerequisites/)。

## 健康检查

```sh
curl http://127.0.0.1:8080/health
```

接口返回 `{"status":"ok"}`。

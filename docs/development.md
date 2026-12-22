# 本地开发

面向改代码和本地验证。普通使用请看仓库根目录的 [README](../README.md)。

## 环境要求

- Node.js LTS
- Rust stable
- 对应平台的 Tauri 依赖

## 常用命令

安装依赖：

```bash
npm install
```

开发运行：

```bash
npm run tauri -- dev
```

前端构建：

```bash
npm run build
```

运行 Demo 页检查：

```bash
npm test
```

运行 Rust 测试：

```bash
cd src-tauri
cargo test
```

功能改完后需要跑完全部测试：`npm test`、`npm run build`，以及 `src-tauri` 目录下的 `cargo test`。

## 本地打包

只有明确需要安装包时再执行：

```bash
npm run tauri -- build
```

打包产物位置：

```text
src-tauri/target/release/bundle/
```

Windows 也可以用 `npm run build:local`。不要在未要求时覆盖已安装版本。

## 介绍站

静态介绍站在 `site/`。本地预览：

```bash
python -m http.server 4173 --directory site
```

然后打开 `http://127.0.0.1:4173/`。推送到 `main` 后，由 `.github/workflows/pages.yml` 发布到 GitHub Pages。仓库 Settings → Pages 的 Source 需要选 GitHub Actions。

## 仓库忽略内容

`.gitignore` 已排除这些内容：

- `node_modules/`、`dist/`、`src-tauri/target/`、`src-tauri/gen/`
- 日志、缓存和临时文件
- `.env`、`.env.*`
- 迁移包：`*.zip`、`*.zip.enc`
- 私钥或证书：`*.pem`、`*.key`、`*.p12`、`*.pfx`
- 系统和编辑器文件

账号 token、API Key、加密 profile 和迁移包都不能写进日志、测试 fixture 或普通文档。

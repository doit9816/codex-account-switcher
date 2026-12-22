# 构建与发布

面向维护者。普通用户下载安装包请看 [README](../README.md)。

未经明确要求，不要 push `main`、不要 push tag、不要创建 Release。

## GitHub Actions

仓库包含这些工作流：

- `.github/workflows/ci.yml`
  - 在 push、pull request、手动触发时运行前端构建和 Rust 测试。
- `.github/workflows/release.yml`
  - 手动触发或推送 `codex-account-switcher-v0.1.1` 这类 tag 时运行。
  - 自动构建 Windows、Linux、macOS Apple Silicon、macOS Intel 版本。
  - tag 构建会生成 GitHub Release，并上传安装包、更新签名和 `latest.json`。
- `.github/workflows/pages.yml`
  - 在 `site/` 变更并推送到 `main` 时，把介绍站发布到 GitHub Pages。
  - 首次发布前，到仓库 Settings → Pages，把 Source 设为 GitHub Actions。
  - 站点地址：`https://doit9816.github.io/codex-account-switcher/`

当前发布包默认未做 Apple 公证，Windows 安装包也未做代码签名。用户侧处理方式见 README。

## 自动升级配置

CodexSwitcher 使用 Tauri v2 updater 和 GitHub Releases：

- 更新地址：`https://github.com/doit9816/codex-account-switcher/releases/latest/download/latest.json`
- updater 公钥保存在 `src-tauri/tauri.conf.json`。
- updater 私钥必须保密，并配置到 GitHub Actions Secrets：
  - `TAURI_SIGNING_PRIVATE_KEY`
  - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`：如果生成 key 时没有密码可以留空。

生成或轮换 updater key：

```bash
npm run tauri signer generate -- --ci -w ~/.codexswitcher-updater.key
```

发布新版本时，打 tag 前先运行版本同步脚本。它会同步更新 `package.json`、`package-lock.json`、`src-tauri/Cargo.toml`、`src-tauri/Cargo.lock`、`src-tauri/tauri.conf.json`，确保 Release workflow 的 tag 版本校验通过。已安装客户端会通过软件内「检查更新」发现新的 stable release。

创建发版 tag：

```bash
npm run release:version -- 0.1.15
git add package.json package-lock.json src-tauri/Cargo.toml src-tauri/Cargo.lock src-tauri/tauri.conf.json
git commit -m "Bump version to 0.1.15"
git tag codex-account-switcher-v0.1.15
git push origin main
git push origin codex-account-switcher-v0.1.15
```

如果 Release 上传失败，通常是仓库权限问题。到 GitHub 仓库设置：

```text
Settings -> Actions -> General -> Workflow permissions -> Read and write permissions
```

## 只发布这个工具

这个目录可以作为独立 GitHub 仓库根目录发布。

直接发布：

```bash
cd tools/codex-account-switcher
git init
git add .
git commit -m "Initial CodexSwitcher release"
git branch -M main
git remote add origin git@github.com:<owner>/<repo>.git
git push -u origin main
```

也可以从父级工作区执行脚本：

```powershell
tools/codex-account-switcher/scripts/publish-to-github.ps1 `
  -RemoteUrl git@github.com:<owner>/<repo>.git
```

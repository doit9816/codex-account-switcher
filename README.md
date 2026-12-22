# CodexSwitcher

CodexSwitcher 用来在本机管理多个 Codex / ChatGPT 账号：导入登录、查看额度、切换当前账号，并在需要时把账号迁到另一台电脑。

> 本工具只管理你自己有权使用的账号文件。不做自动登录、不绕过验证码、不绕过平台限制。

![仪表板截图](docs/screenshots/dashboard.png)

介绍站：[https://doit9816.github.io/codex-account-switcher/](https://doit9816.github.io/codex-account-switcher/)

## 下载安装

到 [GitHub Releases](https://github.com/doit9816/codex-account-switcher/releases) 下载对应平台的安装包：

- Windows：`CodexSwitcher_*_x64-setup.exe`
- macOS Apple Silicon：`CodexSwitcher_*_aarch64.dmg`
- macOS Intel：`CodexSwitcher_*_x64.dmg`
- Linux：`.deb`、`.rpm` 或 `.AppImage`

安装后打开一次主界面。之后可以在软件里点「检查更新」。

未签名安装包可能触发系统提示：

- Windows 可能出现 SmartScreen，选择仍要运行即可。
- macOS 若提示“已损坏，无法打开”，先去掉下载隔离标记：

```bash
xattr -dr com.apple.quarantine ~/Downloads/CodexSwitcher_*.dmg
open ~/Downloads/CodexSwitcher_*.dmg
```

如果已经拖到应用程序目录：

```bash
xattr -dr com.apple.quarantine "/Applications/CodexSwitcher.app"
open "/Applications/CodexSwitcher.app"
```

## 第一次使用

1. 先确保本机 Codex 已经登录过一次。
2. 打开 CodexSwitcher，确认设置里的 Codex 目录正确。默认是 `~/.codex`。
3. 点「导入当前」，把现在的登录保存成一个账号。
4. 再点「添加账号」，用「OAuth 授权」「Token / JSON」或「API Key」加入其他账号。
5. 在账号卡片上点「探测额度」，确认账号可用。
6. 点「切换」。如果 Codex 正在运行，按提示处理后再继续。

切换会改写本机 `~/.codex/auth.json`。切换前会自动备份。当前正在使用的账号 token 交给 Codex 自己刷新。

## 日常怎么用

### 管理账号

仪表板里可以给账号改别名、启用状态、优先级、冷却时间和限额。系统托盘也能做常用快捷操作。

界面语言可跟随系统，也可手动选简体中文、English 或繁體中文。额度探测和更新检查可以走 HTTP / SOCKS 代理，在设置页填写即可。代理只影响这些请求，不改系统代理。

### 添加 API Provider

点「添加账号」→「API Key」，填写名称、接口地址、模型和 Key。

- `openai_responses` 可以直接切换给 Codex 使用。
- `openai_chat` 和 `anthropic` 需要先到「路由」页启动本地服务，再一键接管 Codex。

网站也可以用按钮把 API Provider 送到本机。安装并打开过 CodexSwitcher 后，点网页上的导入按钮，在确认框核对名称、地址、模型和打码后的 Key，再点「导入」。默认只加入账号列表。需要立刻切换时，打开「导入后切换到此账号」。

协议细节和网站接入说明见 [`docs/deeplink.md`](docs/deeplink.md)。

### 用路由自动选账号

打开「路由」页：

1. 保存监听地址和端口。只在本机使用时保持 `127.0.0.1`。
2. 选择路由模式，例如自动会话粘性或固定账号。
3. 启动路由服务。
4. 点「一键接管 Codex」。软件会备份当前 Codex 配置，并把请求转到本地路由。
5. 用完后点「恢复配置」，Codex 会回到接管前的登录状态。

更完整的调度和协议说明见 [`docs/provider-routing.md`](docs/provider-routing.md)。

### 换电脑或同步到其他设备

打开「多设备共享」页：

- 导出迁移包，到新电脑导入。建议设置至少 8 位口令，导出加密包。
- 也可以创建共享组，用分享码连接其他设备并同步账号。

默认会迁移账号、规则、应用设置和 `config.toml` 等配置。需要时再勾选对话记录。`installation_id`、沙盒目录和机器绑定日志不会进入迁移包。

明文 `.zip` 里包含可读的授权信息，不要发给别人，也不要提交到仓库。

## 数据放在哪里

Windows 默认目录：

```text
C:\Users\<你>\AppData\Roaming\local.codex.account-switcher\
```

里面主要是加密后的账号快照和应用设置。请把这个目录和迁移包当作敏感数据保管。

## 更多文档

- [网页一键导入](docs/deeplink.md)
- [Provider 适配与路由调度](docs/provider-routing.md)
- [更新日志](CHANGELOG.md)
- [本地开发](docs/development.md)
- [构建与发布](docs/release.md)
- [介绍站源码](site/index.html)

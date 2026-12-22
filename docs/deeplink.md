# 网页一键导入

安装并至少打开一次 CodexSwitcher 后，系统会注册 `codexswitcher://`。网站按钮可以用这个协议把 API Provider 送到客户端。

## 用户怎么用

1. 安装 CodexSwitcher，并打开一次主界面。
2. 在网页上点击导入按钮。浏览器会询问是否打开 CodexSwitcher。
3. 客户端弹出确认框，展示名称、接口地址、模型、协议和打码后的 API Key。
4. 核对无误后点「导入」。默认只加入账号列表，不改当前 Codex 登录。需要立刻切换时，打开确认框里的「导入后切换到此账号」。

## 本地试用 Demo

1. 先运行客户端，例如 `npm run tauri -- dev`。
2. 浏览器打开 [`public/deeplink-demo.html`](../public/deeplink-demo.html)。开发服务启动后，也可以访问 `http://127.0.0.1:1420/deeplink-demo.html`。
3. 填写名称、地址、模型和占位 Key，点「导入到 CodexSwitcher」。

## 自有协议格式

```text
codexswitcher://v1/import?name=Demo%20API&endpoint=https%3A%2F%2Fapi.example.com%2Fv1&apiKey=sk-demo-placeholder&model=gpt-5.4&apiFormat=openai_responses
```

| 参数 | 说明 |
|------|------|
| `name` | 供应商名称，必填。也可用 `alias`。 |
| `endpoint` | 接口地址，需为 `http://` 或 `https://`。也可用 `baseUrl`。多个地址用英文逗号分隔时，取第一个。不填则使用 `https://api.openai.com/v1`。 |
| `apiKey` | API Key，必填。也可用 `api_key`。 |
| `model` | 模型名。不填时使用 `gpt-5-codex`。 |
| `apiFormat` | 上游协议：`openai_responses`、`openai_chat`、`anthropic`。也可用 `wireApi`。不填时使用 Responses。 |
| `notes` | 备注。 |
| `enabled` | 确认框里「导入后切换到此账号」的初始值，写 `true` 或 `false`。不写时默认关闭。 |
| `config` | 可选。Base64 编码的 Codex `config.toml`，或 `{"auth":{"OPENAI_API_KEY":"..."},"config":"<toml>"}`。URL 参数优先于 config。 |

生成链接时用 `URLSearchParams` 或等价函数做 URL 转义。`config` 这类整段内容先做 Base64，再放进查询参数。

## 网站接入建议

- 按钮必须由用户点击触发。页面加载时自动跳转通常会被浏览器拦截。
- 带 Key 的链接等同于 Key 本身。真实站点应在用户登录后由后端按该用户自己的 Key 生成链接，不要写进公开页面、日志或统计。
- 一次只导入一条链接。用户还没处理完上一条时再点新的，客户端只保留最新一条。
- 没反应时，先确认已经安装并打开过 CodexSwitcher，并在浏览器提示里选择打开。

## CC Switch 供应商链接

客户端内部也能识别面向 Codex 的 CC Switch 供应商链接，格式为：

```text
ccswitch://v1/import?resource=provider&app=codex&name=Demo%20API&endpoint=https%3A%2F%2Fapi.example.com%2Fv1&apiKey=sk-demo-placeholder&model=gpt-5.4
```

这类链接必须带 `resource=provider` 和 `app=codex`。面向其他应用，或 MCP / 提示词 / Skill 的链接会被拒绝。如果电脑上同时安装了 CC Switch，系统只会把 `ccswitch://` 交给其中一个应用。需要稳定打开 CodexSwitcher 时，请使用 `codexswitcher://`。

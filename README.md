<p align="center"><img src="src-tauri/icons/128x128@2x.png" alt="Codex Quota" width="78"></p>

<h1 align="center">Codex Quota</h1>

<p align="center"><strong>在 macOS 和 Windows 上查看 Codex 与 Antigravity 的额度和本机用量。</strong></p>

<p align="center"><a href="https://sunpm.github.io/codex-quota/">官网</a> · <a href="#下载与安装"><strong>下载安装</strong></a> · <a href="https://sunpm.github.io/codex-quota/demo/">在线体验</a> · <a href="https://sunpm.github.io/codex-quota/usage/">快速开始</a> · <a href="https://sunpm.github.io/codex-quota/changelog/">更新日志</a></p>

[![Codex Quota 用量分析与菜单栏面板，展示示例数据中的 Token 趋势、估算费用、剩余额度和重置时间](docs/images/readme/cover.png)](https://sunpm.github.io/codex-quota/demo/)

## 下载与安装

**macOS 13+ · Homebrew**　[从 DMG 迁移](docs/release-notes.md#在-macos-上安装)

```sh
brew install --cask sunpm/tap/codex-quota
```

| 系统 | [最新正式版](https://github.com/sunpm/codex-quota/releases/latest)安装包 |
| --- | --- |
| macOS 13+ | [Apple Silicon](https://github.com/sunpm/codex-quota/releases/latest/download/CodexQuota-macOS-AppleSilicon.dmg) · [Intel](https://github.com/sunpm/codex-quota/releases/latest/download/CodexQuota-macOS-Intel.dmg) |
| Windows 10 / 11 | [x64 安装程序](https://github.com/sunpm/codex-quota/releases/latest/download/CodexQuota-Windows-x64-setup.exe) |

安装包尚未经过 Apple 公证或 Windows 代码签名。[选择芯片与首次打开](https://sunpm.github.io/codex-quota/install/)

## 开始使用

在「用量」选择「7 天」，直接查看本机已有的会话记录。用量可能包含多个账号，费用按 API 单价估算，不代表订阅账单。

需要查看剩余额度时，在「设置 → 监测与通知」开启对应服务。

- **Codex** 通过已登录 ChatGPT 的 [Codex CLI](https://learn.chatgpt.com/docs/codex/cli) 查询，支持个人额度历史与提醒。Windows 需使用原生版 CLI。
- **Antigravity** 额度监测默认关闭，可选 [IDE、桌面 App 或 CLI](docs/quota/#antigravity-额度)。只有 CLI 来源需要安装并登录 [`agy`](https://github.com/google-antigravity/antigravity-cli)。

[快速开始](docs/usage.md) · [常见问题](docs/faq/) · [反馈问题](https://github.com/sunpm/codex-quota/issues)

## 功能一览

- [从 Codex 额度曲线追到同期记录](docs/quota/#追溯额度消耗)，查看项目、对话和子代理的消耗。
- [对比模型性能](docs/analysis/#模型性能)，核对首字等待时间和输出速度。
- [从菜单栏或托盘查看余量](docs/quota/#菜单栏与系统托盘)，设置 Codex [低额度与恢复提醒](docs/notifications/)。
- [分享用量图片](docs/analysis/#分享用量图片)，或在共享屏幕时开启[隐私模式](docs/analysis/#分享屏幕时隐藏身份)。

<details>
<summary>查看功能截图</summary>

**额度监测**

[![Codex 5 小时额度、重置倒计时和积分余额](docs/images/readme/quota.png)](docs/images/showcase/quota-dark.png)

**Token 用量与费用**

[![新增输入、输出、缓存命中与缓存写入的 Token 构成](docs/images/readme/tokens.png)](docs/images/showcase/usage-dark.png)

**项目与对话分析**

[![单次请求的耗时和费用，以及本对话与子代理的用量](docs/images/readme/details.png)](docs/images/showcase/threads-dark.png)

**菜单栏与系统托盘**

[![悬浮面板中的近期估算费用和 Token 活动热力图](docs/images/readme/tray.png)](docs/images/showcase/tray-dark.png)

**额度提醒**

![分别设置 Codex 5 小时和 7 天窗口的低额度阈值](docs/images/readme/alerts.png)

**隐私模式**

![通用设置中已开启隐私模式](docs/images/readme/privacy.png)

</details>

## 开发与许可

[开发与构建](docs/development.md) · [官网预览](docs/development.md#官网与使用文档) · [升级与发布](docs/updating.md) · [第三方许可](THIRD_PARTY_NOTICES.md)

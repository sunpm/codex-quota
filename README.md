<p align="center"><img src="src-tauri/icons/128x128@2x.png" alt="Codex Quota" width="112"></p>

<h1 align="center">Codex Quota</h1>

<p align="center"><strong>看清 Codex 和 Antigravity 的额度与用量。</strong></p>

<p align="center">
  <a href="https://github.com/sunpm/codex-quota/releases/latest"><img src="https://img.shields.io/github/v/release/sunpm/codex-quota?label=Release&amp;color=087F79" alt="最新正式版"></a>
  <img src="https://img.shields.io/badge/macOS-13%2B-303942" alt="macOS 13+">
  <img src="https://img.shields.io/badge/Windows-10%20%2F%2011%20x64-303942" alt="Windows 10 / 11 x64">
</p>

<p align="center"><a href="https://sunpm.github.io/codex-quota/">官网</a> · <a href="https://sunpm.github.io/codex-quota/install/"><strong>下载安装</strong></a> · <a href="https://sunpm.github.io/codex-quota/demo/"><strong>在线体验</strong></a> · <a href="https://sunpm.github.io/codex-quota/usage/">文档</a> · <a href="https://sunpm.github.io/codex-quota/changelog/">更新日志</a></p>

[![Codex Quota 用量分析与菜单栏面板，展示示例数据中的 Token 趋势、估算费用、剩余额度和重置时间](docs/images/readme/cover.png)](https://sunpm.github.io/codex-quota/demo/)

## 核心功能

<table>
<tr>
<td width="50%" valign="top">
<p><strong>额度监测</strong></p>
<a href="docs/images/showcase/quota-dark.png"><img src="docs/images/readme/quota.png" alt="Codex 5 小时额度、重置倒计时和积分余额"></a>
<p>查看各窗口或模型的余量与重置时间。点击 Codex 消耗曲线的上升区段，追溯同期用量。</p>
</td>
<td width="50%" valign="top">
<p><strong>Token 用量与费用</strong></p>
<a href="docs/images/showcase/usage-dark.png"><img src="docs/images/readme/tokens.png" alt="新增输入、输出、缓存命中与缓存写入的 Token 构成"></a>
<p>查看 <a href="docs/images/showcase/cycle-dark.png">Codex 本轮 5 小时或 7 天</a>的用量，或在热力图上拖选日期，对比模型和项目消耗。费用按 API 单价估算，<strong>不代表订阅账单</strong>。</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<p><strong>项目与对话分析</strong></p>
<a href="docs/images/showcase/threads-dark.png"><img src="docs/images/readme/details.png" alt="单次请求的耗时和费用，以及本对话与子代理的用量"></a>
<p>从对话排行打开详情，查看<a href="docs/images/showcase/session-dark.png">首字等待时间和输出速度</a>，分开核算本对话与子代理的消耗。</p>
</td>
<td width="50%" valign="top">
<p><strong>菜单栏与系统托盘</strong></p>
<a href="docs/images/showcase/tray-dark.png"><img src="docs/images/readme/tray.png" alt="悬浮面板中的近期估算费用和 Token 活动热力图"></a>
<p>点开悬浮面板，查看额度、近期费用和 Token 活动。macOS 菜单栏还可直接显示今日 Token 和估算费用。</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<p><strong>额度提醒</strong></p>
<a href="docs/images/readme/alerts.png"><img src="docs/images/readme/alerts.png" alt="分别设置 Codex 5 小时和 7 天窗口的低额度阈值"></a>
<p>为 Codex 各窗口设置低额度提醒，也可在额度恢复时、重置前或重置卡到期前收到通知。</p>
</td>
<td width="50%" valign="top">
<p><strong>本地数据与隐私</strong></p>
<a href="docs/images/readme/privacy.png"><img src="docs/images/readme/privacy.png" alt="通用设置中已开启隐私模式"></a>
<p>按服务管理本机用量历史和模型定价。共享屏幕时，开启隐私模式，用编号代替项目和对话名称。</p>
</td>
</tr>
</table>

在<a href="docs/images/showcase/details-dark.png">「明细 → 按记录」</a>中，悬停模型名查看 Codex 思考强度，点击时间核对<a href="docs/images/showcase/cost-dark.png">费用拆分</a>。可按筛选条件导出 CSV，或在 Codex 中打开能定位的本机对话。

## 支持的服务

两项服务都支持本机 Token 分析、费用估算和 AIHOT 公开重置动态通知。公开动态不代表个人额度已恢复。

<img src="docs/images/readme/codex.svg" width="16" alt=""> **Codex** 通过已登录 ChatGPT 的 [Codex CLI](https://learn.chatgpt.com/docs/codex/cli) 查询额度，支持个人额度历史与提醒。Windows 需使用原生 CLI。用量来自普通和压缩会话日志。

<img src="src/assets/antigravity.svg" width="16" alt=""> **Antigravity** 额度监测默认关闭，开启后可选 [IDE 快照、桌面 App 模型面板或 CLI](docs/quota/README.md#antigravity-额度)。只有 CLI 来源需要安装并登录 [`agy`](https://github.com/google-antigravity/antigravity-cli)。个人额度仅供本次运行查看。用量来自 CLI、桌面端、独立 ACP 和 T3 Code 的 [JSONL 或 SQLite 记录](docs/data/README.md#antigravity-本地历史)。

## 下载与安装

**macOS 13+ · Homebrew**

如果之前用 DMG 安装过，先退出 Codex Quota，将原来的应用移出「应用程序」，再运行下方命令。

```sh
brew install --cask sunpm/tap/codex-quota
```

| 系统 | 下载最新正式版 |
| --- | --- |
| macOS 13+ | [Apple Silicon](https://github.com/sunpm/codex-quota/releases/latest/download/CodexQuota-macOS-AppleSilicon.dmg) · [Intel](https://github.com/sunpm/codex-quota/releases/latest/download/CodexQuota-macOS-Intel.dmg) |
| Windows 10 / 11 | [x64 安装程序](https://github.com/sunpm/codex-quota/releases/latest/download/CodexQuota-Windows-x64-setup.exe) |

- **macOS** 在苹果菜单的「关于本机」确认芯片类型。打开 DMG，将 Codex Quota 拖入「应用程序」。
- **Windows** 运行安装程序。如果缺少 WebView2 Runtime，按提示安装即可。

安装包尚未经过 Apple 公证或 Windows 代码签名。[首次打开指引](docs/release-notes.md) · [GitHub Releases](https://github.com/sunpm/codex-quota/releases)

## 快速开始

1. 在「用量」选择「7 天」，查看本机已有的会话记录。用量分析无需开启额度监测，可能包含多个账号的记录。
2. 在「设置 → 监测与通知」开启需要的服务和提醒，前往「额度」查看余量与重置倒计时。
3. 在对应服务的监测设置中，选择是否在菜单栏或系统托盘显示额度。

## 文档与反馈

[用量与明细](docs/analysis/) · [额度监测](docs/quota/) · [提醒设置](docs/notifications/) · [数据与定价](docs/data/)

[常见问题](docs/faq/) · [反馈问题](https://github.com/sunpm/codex-quota/issues)

[开发与构建](docs/development.md) · [官网预览](docs/development.md#官网与使用文档) · [升级与发布](docs/updating.md) · [第三方许可](THIRD_PARTY_NOTICES.md)

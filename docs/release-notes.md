## 在 macOS 上安装

支持 macOS 13 或更高版本。使用 Homebrew 安装时会自动选择对应芯片的版本。

从 DMG 版改用 Homebrew 时，先在应用菜单中选择「退出 Codex Quota」，将原来的 **Codex Quota.app** 暂时移出「应用程序」，再运行下方命令。

```sh
brew install --cask sunpm/tap/codex-quota
```

手动安装时，从苹果菜单打开「关于本机」，按显示的芯片或处理器选择 DMG。

| 关于本机 | 安装包 |
| --- | --- |
| 「芯片」显示 Apple 芯片 | `CodexQuota-macOS-AppleSilicon.dmg` |
| 「处理器」显示 Intel | `CodexQuota-macOS-Intel.dmg` |

打开 DMG，将 **Codex Quota** 拖入「应用程序」，再从「应用程序」启动。

### 首次打开时提示无法验证开发者

当前 Mac 安装包未经 Apple 公证。如果系统提示无法验证开发者或无法检查 App，在确认安装包来自[项目发行页](https://github.com/sunpm/codex-quota/releases)后，关闭提示，打开「系统设置 → 隐私与安全性」，找到 Codex Quota 并选择「仍要打开」，再按系统提示确认。[Apple 首次打开说明](https://support.apple.com/zh-cn/102445)

<details>
<summary>通过终端打开</summary>

确认安装包来源后，也可以在终端移除该应用的下载隔离标记并启动。以下命令适用于已将应用拖入「应用程序」的情况。

```bash
xattr -dr com.apple.quarantine "/Applications/Codex Quota.app"
open "/Applications/Codex Quota.app"
```

</details>

## 在 Windows 上安装

在 Windows 10 或 11 x64 上，运行 `CodexQuota-Windows-x64-setup.exe`，按提示完成安装。当前安装器未提供 Windows 代码签名，如果系统提示发布者未知，请核对下载来源。缺少 Microsoft Edge WebView2 Runtime 时，安装器会引导安装。

## 第一次查看数据

打开 Codex Quota，在「用量」查看本机已有的 Codex 或 Antigravity 会话记录。查看剩余额度时，前往「设置 → 监测与通知」，开启所需服务的额度监测。Codex 需要已登录的 Codex CLI。Antigravity 可以选择已同步额度的 IDE、已打开「设置 → 模型」面板的独立桌面 App，或已登录的 Antigravity CLI。

## 更新已有版本

**Homebrew 升级**　退出 Codex Quota 后运行以下命令。

```sh
brew upgrade --cask sunpm/tap/codex-quota
```

- **跨平台版（0.23 起）** 默认自动检查更新，也可前往「设置 → 通用 → 软件更新」点击「检查更新」。确认安装后，应用会下载更新并在安装完成后重启。
- **旧 Mac 版（Swift / Sparkle）** 先按 `⌘Q` 退出旧版，再通过 Homebrew 或 DMG 安装新版。新版沿用原有设置和用量历史，之后可在应用内更新。

如果安装或更新仍未完成，可附上系统版本、安装包名称和错误提示[反馈问题](https://github.com/sunpm/codex-quota/issues)。

# Codex Quota 原生桌面小组件可行性

2026-12-10 · 技术评估，尚未集成或实机验证

**建议暂缓独立原生扩展。** 菜单栏和托盘已支持快速查看额度。WidgetKit 的独有价值是用户可在桌面和通知中心安排自己的布局，在主应用退出后继续查看最后一次摘要。如果用户主要想在桌面空闲时回顾用量，优先验证 macOS 中号组件。

## 显示内容与数据时效

![小号和中号桌面小组件设计原型，数据为示例](../images/widget-prototype.png)

| 尺寸 | 内容 | 数据不足时 |
| --- | --- | --- |
| 小号 | 服务名、5h 和 7d 剩余比例、重置倒计时、读数时间 | 只列来源提供的窗口。未标周期的窗口保留实际名称，未知时间显示「—」。 |
| 中号 | 双窗口余量条、今日 Tokens、今日估算费用、最近 7 个本地自然日的 Token 趋势、读数时间 | 缺价保留 Token，费用沿用主窗口口径。缺采样的日期留空。 |

建议每个组件显示一项服务，沿用现有监测与显示偏好。双服务时取用户已选的可见服务，只有一项时直接使用该项。关闭监测或切换数据来源后，下一次写入应清除旧来源的展示数据。WidgetKit 已渲染的内容可能延迟更新。

主应用的额度监测与用量扫描各自更新，快照分别记录时间。主窗口隐藏后，本机用量扫描可能暂停，不能用新额度时间替代上次扫描时间。跨本地午夜时将旧的「今日」改为实际日期，待下次扫描后再显示今天。Antigravity IDE 只提供本地读数，重复读取应保留最近变化时间。

Apple 为经常查看的小组件给出的典型预算为每天 40–70 次，常见间隔约 15–60 分钟，系统会按使用情况调整。倒计时可用 SwiftUI 的有界 `Text(timerInterval:countsDown:)` 在系统端更新。时间线预置过期、午夜和重置节点，归零后等待真实读数。上次成功时间应常显，读取失败或超出有效期时标为过期。关窗后后台仍能更新额度，彻底退出后只剩最后一次快照，扩展无法推断新的余量。 [Apple 刷新预算](https://developer.apple.com/documentation/widgetkit/keeping-a-widget-up-to-date) · [动态日期](https://developer.apple.com/documentation/widgetkit/displaying-dynamic-dates)

## macOS 接入

桌面摆放从 macOS 14 Sonoma 开始。建议维持主应用 macOS 13+，首版扩展单独面向 macOS 14+，在 macOS 13 验证主应用安装和启动兼容。若需要 macOS 13 通知中心，再单列低版本布局和宿主验收。 [Apple Sonoma](https://www.apple.com/newsroom/2023/06/macos-sonoma-brings-new-capabilities-for-elevating-productivity-and-creativity/) · [Widget Extension](https://developer.apple.com/documentation/widgetkit/creating-a-widget-extension)

1. **工程。** 保留 Tauri 主程序，增加一个仅构建 SwiftUI / WidgetKit 扩展的小型 Xcode 工程，产出独立 Bundle ID 的 `.appex`。按主程序各自的 arm64、x86_64 目标编译，并同步版本号。扩展使用系统字体和背景，检查桌面淡化、浅色、深色和通知中心。
2. **共享。** 主应用从已有快照投影所需字段，原子替换 App Group 容器中的一份版本化 JSON。通过系统 API 定位容器。扩展只读该文件，按版本、数据时效和可用状态渲染。文件只需服务、各窗口余量和重置时刻、统计日期、汇总值、趋势和采样时间。账号、路径、对话、日志、密钥与网络请求均留在扩展之外。首次启动、文件不可读或版本不支持时显示不可用。
3. **更新。** 额度观测或本地扫描完成时写入变化的摘要，主程序通过小型原生桥调用 `WidgetCenter.reloadTimelines(ofKind:)`。合并相同内容的重复请求，保留有效采样时间变化。扩展的 TimelineProvider 只重读共享文件。系统决定实际显示时间。
4. **身份。** 主应用和沙盒扩展使用同一开发团队、相同 App Group entitlement。macOS 可使用团队 ID 前缀的组名，这种格式无需另行注册组或仅为该组配置描述文件。若选择注册式组名，需核对描述文件授权。正式分发按 Developer ID 签名和公证评估，现有 ad-hoc 与 Tauri 更新签名不能提供同一开发团队的身份。 [Apple App Groups](https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.security.application-groups) · [既有应用访问共享容器](https://developer.apple.com/documentation/xcode/accessing-app-group-containers)
5. **打包。** 在现有 `scripts/build.mjs` 的 Mac 目标中先构建并签署扩展，验证 Tauri 的 `bundle.macOS.files` 将扩展完整放入 `Contents/PlugIns`，再签主应用并核验二者的签名、授权与版本。应在生成 DMG 和签名更新归档前完成嵌入，避免安装包与更新包内容不一致。需做一次真实打包验证，尤其检查嵌套签名是否由打包器保留。 [Tauri MacConfig](https://v2.tauri.app/reference/config/#macconfig) · [Apple 嵌套签名顺序](https://developer.apple.com/documentation/xcode/using-the-latest-code-signature-format)
6. **发布。** 在 GitHub Actions 的两个 Mac 目标核对 Xcode、SDK 和部署版本，按共享工作流支持的方式传递平台签名、公证配置。若共享接口不支持，需另行调整共享工作流并更新固定引用。保留现有 updater 的归档、验签和清单流程。真实验证需覆盖首次安装、旧版升级后已添加组件恢复、组件移除、服务停用、主程序退出与断网过期。 [项目打包与发布流程](../updating.md)

**需先确认 Antigravity 的落盘范围。** 现行决策将其额度保留在本次运行内存中。跨进程读取最后一次额度会新增持久化，即使文件只保留最新摘要。若采用该方案，需要明确允许保存哪些字段、何时清除，以及退出后是否仍可见。未批准前应沿用内存范围。 [项目数据约定](../../PRODUCT.md)

## Windows 对应能力

Windows 11 的 Widgets Board 由用户按 Win+W 等方式调出。Windows 10 缺少同一宿主。桌面应用路径需要带包身份的 Win32 Provider、Windows App SDK、组件清单注册和 Adaptive Card 等展示内容。微软示例使用 MSIX 和 COM 激活，现有 NSIS 安装器需额外处理注册、签名、升级与卸载。PWA 路径依赖浏览器和 Service Worker，复用本地私有快照仍需新增数据通道。两条路线对编程时常驻查看的收益都很低，建议 Windows 10 / 11 继续使用托盘和现有面板。 [Windows Widgets](https://learn.microsoft.com/windows/apps/design/widgets/) · [Provider 选项](https://learn.microsoft.com/en-us/windows/apps/develop/widgets/widget-providers) · [微软桌面打包示例](https://learn.microsoft.com/en-us/windows/apps/develop/widgets/implement-widget-provider-cs)

## 同类实现与已知问题

- **QuotaView，GPL-3.0-only。** 主程序投影并原子写入共享 JSON，扩展仅解码。其 15 分钟有效期和最短 5 分钟重读请求是应用选择。当前写入器仍取 Codex 主窗口，双服务和两窗口需独立设计。上游曾因内存字体无法在系统宿主重建导致组件空白，说明通过编译和产生时间线后仍需检查桌面实显。 [设计与故障记录](https://github.com/Duoasa/QuotaView/blob/main/docs/design/quotaview-widgetkit-solution.md) · [写入器](https://github.com/Duoasa/QuotaView/blob/main/Sources/QuotaView/App/QuotaViewWidgetSnapshotWriter.swift) · [扩展](https://github.com/Duoasa/QuotaView/blob/main/Sources/QuotaViewWidget/QuotaViewWidget.swift)
- **CodexBar，MIT。** 通过专门的扩展工程和打包脚本构建小组件。近期维护记录覆盖重复写入、定向重载和不可用来源表达。可借鉴这些边界，当前项目保留自己的构建入口。 [许可证](https://github.com/steipete/CodexBar/blob/main/LICENSE) · [打包脚本](https://github.com/steipete/CodexBar/blob/main/Scripts/package_app.sh) · [维护记录](https://github.com/steipete/CodexBar/blob/main/CHANGELOG.md)

## 实施成本与决策

以下为一名熟悉对应平台的开发者的粗估，假设开发团队、证书和测试机器可用，未计外部审批、等待和后续系统适配。

| 范围 | 预计投入 | 验收重点 |
| --- | ---: | --- |
| macOS 技术验证 | 2–3 人日 | 用模拟摘要打通真实签名、共享组、扩展发现和桌面渲染 |
| macOS 双尺寸与快照 | 3–5 人日 | 两服务、两种尺寸、过期与未知、跨日、浅深色 |
| macOS 构建、升级与回归 | 3–5 人日 | 两种架构、低版本兼容、安装及更新后组件可用 |
| Windows 11 独立 Provider | 另计 6–10 人日 | 包身份、组件板、生命周期、安装与升级，需先验证分发路线 |

macOS 合计约 **8–13 人日**。若决定继续，建议先批准 2–3 人日的技术验证，以真实签名下的共享容器、系统宿主显示及一次完整打包为通过条件，再决定生产集成、Antigravity 快照留存和发布配置。以上结论来自源码和平台文档，尚无本项目签名安装、Windows 组件板或原生升级的实机结果。

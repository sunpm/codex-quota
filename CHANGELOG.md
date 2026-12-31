# 版本历史

以下按仓库 Git 标签和提交记录整理。各版本安装包与发布说明见 [GitHub Releases](https://github.com/sunpm/codex-quota/releases)。旧版本提及的其他服务属于历史功能，当前应用仅接入和展示 Codex 与 Antigravity。

## [0.44.2](https://github.com/sunpm/codex-quota/releases/tag/v0.44.2)

<!-- app-summary -->

### 修复

* 修复 Codex 额度更新停滞、提前重置漏判和重复提醒

<details><summary>完整变更记录</summary>

<!-- Release notes generated using configuration in .github/release.yml at 7a870086392d61a61e0ff2c5afbd2e345726cba6 -->

### What's Changed
#### 更新内容
* fix(quota): 修复 Codex 额度更新停滞、提前重置漏判和重复提醒 by @sunpm in https://github.com/sunpm/codex-quota/pull/130


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.44.1...v0.44.2

</details>

## [0.44.1](https://github.com/sunpm/codex-quota/releases/tag/v0.44.1)

<!-- app-summary -->

### 修复

* 修复重置时间波动导致 Codex 剩余额度停止更新的问题

<details><summary>完整变更记录</summary>

<!-- Release notes generated using configuration in .github/release.yml at e9b8a7c95193fb1bab51110fd7d6995360a65d35 -->

### What's Changed
#### 更新内容
* fix(quota): 修复重置时间波动导致 Codex 剩余额度停止更新的问题 by @sunpm in https://github.com/sunpm/codex-quota/pull/129


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.44.0...v0.44.1

</details>

## [0.44.0](https://github.com/sunpm/codex-quota/releases/tag/v0.44.0)

<!-- app-summary -->

### 新增

* 在更新窗口显示已下载大小和更新包总大小
* 为额度消耗趋势添加渐变填充

### 修复

* 修复 Codex 额度重置后余量回退和重复提醒

<details><summary>完整变更记录</summary>

<!-- Release notes generated using configuration in .github/release.yml at 59c79a01f99a166a58b2cee3bc7d3c12f3e281dd -->

### What's Changed
#### 更新内容
* ci(release): 更新共享发布流程并按 Mac 架构分配构建机 by @sunpm in https://github.com/sunpm/codex-quota/pull/125
* feat(updater): 在更新窗口显示已下载大小和更新包总大小 by @sunpm in https://github.com/sunpm/codex-quota/pull/126
* feat(quota): 为额度消耗趋势添加渐变填充 by @sunpm in https://github.com/sunpm/codex-quota/pull/127
* fix(quota): 修复 Codex 额度重置后余量回退和重复提醒 by @sunpm in https://github.com/sunpm/codex-quota/pull/128


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.43.0...v0.44.0

</details>

## [0.43.0](https://github.com/sunpm/codex-quota/releases/tag/v0.43.0)

<!-- app-summary -->

### 新增

* 显示近七天每日消耗并及时隐藏到期余量
* 分类展示更新摘要，重启后不再重复弹出已读说明

<details><summary>完整变更记录</summary>

<!-- Release notes generated using configuration in .github/release.yml at 0a0daf8cb6109e2870290193237949f48c00ed66 -->

### What's Changed
#### 更新内容
* feat(quota): 显示近七天每日消耗并及时隐藏到期余量 by @sunpm in https://github.com/sunpm/codex-quota/pull/122
* ci(check): 减少重复检查并使用原生 Intel 构建机 by @sunpm in https://github.com/sunpm/codex-quota/pull/123
* feat(updater): 分类展示更新摘要，重启后不再重复弹出已读说明 by @sunpm in https://github.com/sunpm/codex-quota/pull/124


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.42.1...v0.43.0

</details>

## [0.42.1](https://github.com/sunpm/codex-quota/releases/tag/v0.42.1)

<!-- Release notes generated using configuration in .github/release.yml at 48f8eec338e72ae6e20b499c5eda97ccf93f604f -->

### What's Changed
#### 更新内容
* fix(usage): 消除切换排行时的页面闪烁并放慢数字滚动 by @sunpm in https://github.com/sunpm/codex-quota/pull/121


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.42.0...v0.42.1

## [0.42.0](https://github.com/sunpm/codex-quota/releases/tag/v0.42.0)

<!-- Release notes generated using configuration in .github/release.yml at 2e40f49140c932f2f2d21817f3dd10ba4856627a -->

### What's Changed
#### 更新内容
* fix(dialog): 恢复应用内弹窗的进退场动画 by @sunpm in https://github.com/sunpm/codex-quota/pull/114
* feat(settings): 重排设置并统一应用更新流程 by @sunpm in https://github.com/sunpm/codex-quota/pull/115
* fix(updater): 检查更新失败时保留新版和重试入口 by @sunpm in https://github.com/sunpm/codex-quota/pull/116
* feat(usage): 新增模型性能排行、双口径测速和异常记录筛选 by @sunpm in https://github.com/sunpm/codex-quota/pull/117
* feat(tray): 支持在 macOS 菜单栏显示今日 Token 和估算费用 by @sunpm in https://github.com/sunpm/codex-quota/pull/118
* feat(usage): 展示 Token 计价覆盖率并汇总未定价原因 by @sunpm in https://github.com/sunpm/codex-quota/pull/119
* feat(usage): 支持在本地生成和分享用量图片 by @sunpm in https://github.com/sunpm/codex-quota/pull/120


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.41.1...v0.42.0

## [0.41.1](https://github.com/sunpm/codex-quota/releases/tag/v0.41.1)

<!-- Release notes generated using configuration in .github/release.yml at 149f2c5d67e867a09837bfa2a609b795163e4834 -->

### What's Changed
#### 更新内容
* perf(usage): 减少后台用量扫描和明细搜索的重复查询 by @sunpm in https://github.com/sunpm/codex-quota/pull/113


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.41.0...v0.41.1

## [0.41.0](https://github.com/sunpm/codex-quota/releases/tag/v0.41.0)

<!-- Release notes generated using configuration in .github/release.yml at c2dcdce5a1d0addbf1bb44ba498e478db25e3839 -->

### What's Changed
#### 更新内容
* feat(usage): 支持按额度周期和热力图区间分析用量，展示思考强度并校准速度 by @sunpm in https://github.com/sunpm/codex-quota/pull/112


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.40.3...v0.41.0

## [0.40.3](https://github.com/sunpm/codex-quota/releases/tag/v0.40.3)

<!-- Release notes generated using configuration in .github/release.yml at 8864024720f37187b674ea4b701ddae71b8efffc -->

### What's Changed
#### 更新内容
* feat(usage): 为 Token 统计环图的总用量添加数字动画 by @sunpm in https://github.com/sunpm/codex-quota/pull/110
* feat(settings): 按服务整合菜单栏设置并按可用服务显示筛选 by @sunpm in https://github.com/sunpm/codex-quota/pull/111


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.40.2...v0.40.3

## [0.40.2](https://github.com/sunpm/codex-quota/releases/tag/v0.40.2)

<!-- Release notes generated using configuration in .github/release.yml at c4d4b1860619e15ae29a13e8dad2bdbcbfd14216 -->

### What's Changed
#### 更新内容
* fix(tray): 移除 macOS 菜单栏额度悬停提示 by @sunpm in https://github.com/sunpm/codex-quota/pull/108
* fix(usage): 根据窗口可见性调整本地用量扫描频率 by @sunpm in https://github.com/sunpm/codex-quota/pull/109


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.40.1...v0.40.2

## [0.40.1](https://github.com/sunpm/codex-quota/releases/tag/v0.40.1)

<!-- Release notes generated using configuration in .github/release.yml at 09a828d2f651ade3f7b36e0003ff5a5b7d82e65e -->

### What's Changed
#### 更新内容
* refactor(ui): 统一表单与搜索输入框为 Input 组件 by @sunpm in https://github.com/sunpm/codex-quota/pull/106
* feat(ui): 统一热力图与趋势图的悬停提示 by @sunpm in https://github.com/sunpm/codex-quota/pull/107


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.40.0...v0.40.1

## [0.40.0](https://github.com/sunpm/codex-quota/releases/tag/v0.40.0)

<!-- Release notes generated using configuration in .github/release.yml at b488e36c996e59edcd18d14dd9e6b53c02447255 -->

### What's Changed
#### 更新内容
* refactor(pricing): 拆分官方价格来源刷新并限定模型统计范围 by @sunpm in https://github.com/sunpm/codex-quota/pull/105


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.39.4...v0.40.0

## [0.39.4](https://github.com/sunpm/codex-quota/releases/tag/v0.39.4)

<!-- Release notes generated using configuration in .github/release.yml at 795712175d3384e855888ea723abb282ac9b2a45 -->

### What's Changed
#### 更新内容
* feat(settings): 为隐私模式等七项设置添加悬停说明 by @sunpm in https://github.com/sunpm/codex-quota/pull/104


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.39.3...v0.39.4

## [0.39.3](https://github.com/sunpm/codex-quota/releases/tag/v0.39.3)

<!-- Release notes generated using configuration in .github/release.yml at 79dd346588db5bc46b1e58911ccebf2d748ad809 -->

### What's Changed
#### 更新内容
* feat(usage): 为速度、首字和缓存命中率表头添加说明 by @sunpm in https://github.com/sunpm/codex-quota/pull/103


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.39.2...v0.39.3

## [0.39.2](https://github.com/sunpm/codex-quota/releases/tag/v0.39.2)

<!-- Release notes generated using configuration in .github/release.yml at 58945dd27cd63723596fdd858e50d4314dc9d502 -->

### What's Changed
#### 更新内容
* fix(usage): 按首字后耗时估算输出速度，支持短回复 by @sunpm in https://github.com/sunpm/codex-quota/pull/102


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.39.1...v0.39.2

## [0.39.1](https://github.com/sunpm/codex-quota/releases/tag/v0.39.1)

<!-- Release notes generated using configuration in .github/release.yml at aa4014e92c53a812ac84b3386dc5b71dbb095631 -->

### What's Changed
#### 更新内容
* fix(tray): 放大悬浮面板的每日热力图 by @sunpm in https://github.com/sunpm/codex-quota/pull/100
* fix(usage): 修复刷新和切换筛选时的用量页白屏 by @sunpm in https://github.com/sunpm/codex-quota/pull/101


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.39.0...v0.39.1

## [0.39.0](https://github.com/sunpm/codex-quota/releases/tag/v0.39.0)

<!-- Release notes generated using configuration in .github/release.yml at 1042cf86d4776e6a4712eb67fab1e0b36ebc50d1 -->

### What's Changed
#### 更新内容
* feat(usage): 统一额度与用量的服务筛选，改进时间范围选择 by @sunpm in https://github.com/sunpm/codex-quota/pull/98
* feat(usage): 前置用量和费用，支持自定义明细列 by @sunpm in https://github.com/sunpm/codex-quota/pull/99


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.38.1...v0.39.0

## [0.38.1](https://github.com/sunpm/codex-quota/releases/tag/v0.38.1)

<!-- Release notes generated using configuration in .github/release.yml at fae5b8ee87a9f22d7b4517d7a6cd850ec1ec896f -->

### What's Changed
#### 更新内容
* fix(sidebar): 修复分级菜单高亮拉伸 by @sunpm in https://github.com/sunpm/codex-quota/pull/97


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.38.0...v0.38.1

## [0.38.0](https://github.com/sunpm/codex-quota/releases/tag/v0.38.0)

<!-- Release notes generated using configuration in .github/release.yml at 5d649dec1f290e2e27884213cd914c79bbf544d6 -->

### What's Changed
#### 更新内容
* feat(settings): 将设置分类移入侧栏 by @sunpm in https://github.com/sunpm/codex-quota/pull/95
* feat(quota): 展示周额度用量偏差并默认展开重置卡 by @sunpm in https://github.com/sunpm/codex-quota/pull/96


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.37.0...v0.38.0

## [0.37.0](https://github.com/sunpm/codex-quota/releases/tag/v0.37.0)

<!-- Release notes generated using configuration in .github/release.yml at bf3abe8b1d5377573f415ce6ba101cd523842a1a -->

### What's Changed
#### 更新内容
* perf(usage): 恢复侧栏滑动动画，优化用量查询与分页 by @sunpm in https://github.com/sunpm/codex-quota/pull/92
* fix(tray): 打开右键菜单时收起未固定的悬浮面板 by @sunpm in https://github.com/sunpm/codex-quota/pull/93
* perf(usage): 将用量历史迁移至 SQLite 并按需查询 by @sunpm in https://github.com/sunpm/codex-quota/pull/94


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.36.2...v0.37.0

## [0.36.2](https://github.com/sunpm/codex-quota/releases/tag/v0.36.2)

<!-- Release notes generated using configuration in .github/release.yml at 4beb50100d4982097a84f5d0e4ddb714a1a77a61 -->

### What's Changed
#### 更新内容
* fix(ui): 修复额度悬停和侧栏切换，收紧悬浮面板布局 by @sunpm in https://github.com/sunpm/codex-quota/pull/91


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.36.1...v0.36.2

## [0.36.1](https://github.com/sunpm/codex-quota/releases/tag/v0.36.1)

<!-- Release notes generated using configuration in .github/release.yml at 77d323f985b9a1fd9c9e38910882723d34cc434e -->

### What's Changed
#### 更新内容
* feat(site): 重设计官网与 README，完善额度和用量展示 by @sunpm in https://github.com/sunpm/codex-quota/pull/88
* fix(site): 保持首页深色主题并改善 README 窄屏排版 by @sunpm in https://github.com/sunpm/codex-quota/pull/89
* perf(usage): 降低历史用量和隐藏窗口的内存占用 by @sunpm in https://github.com/sunpm/codex-quota/pull/90


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.36.0...v0.36.1

## [0.36.0](https://github.com/sunpm/codex-quota/releases/tag/v0.36.0)

<!-- Release notes generated using configuration in .github/release.yml at 2baccb8edc4e841a7e36b75bf74111a8a500abf2 -->

### What's Changed
#### 更新内容
* feat(pricing): 补齐 Antigravity 模型定价并按步骤识别 Orchestrator 用量 by @sunpm in https://github.com/sunpm/codex-quota/pull/86
* feat(desktop): 新增隐私模式和对话跳转，优化额度面板 by @sunpm in https://github.com/sunpm/codex-quota/pull/87


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.35.0...v0.36.0

## [0.35.0](https://github.com/sunpm/codex-quota/releases/tag/v0.35.0)

<!-- Release notes generated using configuration in .github/release.yml at 65b44236ea459ade65e05161e204059c7f512eb4 -->

### What's Changed
#### 更新内容
* feat(tray): 完善额度菜单信息 by @sunpm in https://github.com/sunpm/codex-quota/pull/84
* feat(usage): 新增单次对话分析，重构用量概览、额度与设置界面 by @sunpm in https://github.com/sunpm/codex-quota/pull/85


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.34.2...v0.35.0

## [0.34.2](https://github.com/sunpm/codex-quota/releases/tag/v0.34.2)

<!-- Release notes generated using configuration in .github/release.yml at 38f2953f2afd8d9532b64e5a28b3b93eb0ffbfda -->

### What's Changed
#### 更新内容
* fix(额度): 优先提示手动刷新 Antigravity 额度 by @sunpm in https://github.com/sunpm/codex-quota/pull/82
* fix(macOS): 居中菜单栏双行额度的缺失占位线 by @sunpm in https://github.com/sunpm/codex-quota/pull/83


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.34.1...v0.34.2

## [0.34.1](https://github.com/sunpm/codex-quota/releases/tag/v0.34.1)

<!-- Release notes generated using configuration in .github/release.yml at ee6270bc799ff5f9bf752af3959b0be864853606 -->

### What's Changed
#### 更新内容
* fix(macOS): 修复启动时程序坞出现两个图标的问题 by @sunpm in https://github.com/sunpm/codex-quota/pull/81


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.34.0...v0.34.1

## [0.34.0](https://github.com/sunpm/codex-quota/releases/tag/v0.34.0)

<!-- Release notes generated using configuration in .github/release.yml at 0475a45457dbeacbd99d670b11f245f99392e233 -->

### What's Changed
#### 更新内容
* fix(用量): 避免项目归类访问 macOS 受保护目录 by @sunpm in https://github.com/sunpm/codex-quota/pull/79
* feat(macOS): 支持配置关窗和 ⌘Q 行为，优化菜单栏显示 by @sunpm in https://github.com/sunpm/codex-quota/pull/80


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.33.0...v0.34.0

## [0.33.0](https://github.com/sunpm/codex-quota/releases/tag/v0.33.0)

<!-- Release notes generated using configuration in .github/release.yml at b06e4bd064834c521e0d7203052f5cd7cd5fa786 -->

### What's Changed
#### 更新内容
* refactor(用量): 移除跨设备同步，仅统计本机用量 by @sunpm in https://github.com/sunpm/codex-quota/pull/78


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.32.0...v0.33.0

## [0.32.0](https://github.com/sunpm/codex-quota/releases/tag/v0.32.0)

<!-- Release notes generated using configuration in .github/release.yml at a8ba92d606643a42beace39a312d467936145da5 -->

### What's Changed
#### 更新内容
* feat(桌面): 在菜单栏和系统托盘添加额度与用量悬浮面板 by @sunpm in https://github.com/sunpm/codex-quota/pull/76
* feat(macOS): 合并菜单栏入口，双行显示 Codex 和 Antigravity 额度 by @sunpm in https://github.com/sunpm/codex-quota/pull/77


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.31.1...v0.32.0

## [0.31.1](https://github.com/sunpm/codex-quota/releases/tag/v0.31.1)

<!-- Release notes generated using configuration in .github/release.yml at 3c4260173f90e630075b35f9fb6280442d60f83e -->

### What's Changed
#### 更新内容
* fix(额度): Antigravity 短暂提示登录时自动重试 by @sunpm in https://github.com/sunpm/codex-quota/pull/75


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.31.0...v0.31.1

## [0.31.0](https://github.com/sunpm/codex-quota/releases/tag/v0.31.0)

<!-- Release notes generated using configuration in .github/release.yml at 921f08d8c4d488849cc9138dd3f8826fb3e42fd7 -->

### What's Changed
#### 更新内容
* feat(用量): 支持通过 OneDrive 同步 Mac 和 Windows 用量 by @sunpm in https://github.com/sunpm/codex-quota/pull/74


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.30.0...v0.31.0

## [0.30.0](https://github.com/sunpm/codex-quota/releases/tag/v0.30.0)

<!-- Release notes generated using configuration in .github/release.yml at 2aa0573cba73f92c1a90605709a56a5e786f2a4b -->

### What's Changed
#### 更新内容
* feat(用量): 支持通过 iCloud Drive 同步跨 Mac 用量 by @sunpm in https://github.com/sunpm/codex-quota/pull/72


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.29.2...v0.30.0

## [0.29.2](https://github.com/sunpm/codex-quota/releases/tag/v0.29.2)

<!-- Release notes generated using configuration in .github/release.yml at cdc923d24a21bf6be56bfdee7e7129eb27f168bc -->

### What's Changed
#### 更新内容
* fix(界面): 明确周额度使用进度并修复侧栏指标分隔 by @sunpm in https://github.com/sunpm/codex-quota/pull/70
* refactor(额度): 精简本机用量入口 by @sunpm in https://github.com/sunpm/codex-quota/pull/71


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.29.1...v0.29.2

## [0.29.1](https://github.com/sunpm/codex-quota/releases/tag/v0.29.1)

<!-- Release notes generated using configuration in .github/release.yml at 7701a8cce1e8816d482b33dcd099e4509cdd0516 -->

### What's Changed
#### 更新内容
* fix(用量): 默认显示今天且仅保留明细视图与排序偏好 by @sunpm in https://github.com/sunpm/codex-quota/pull/69


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.29.0...v0.29.1

## [0.29.0](https://github.com/sunpm/codex-quota/releases/tag/v0.29.0)

<!-- Release notes generated using configuration in .github/release.yml at 989ef4894d3b52ad59cd24f00f333d7bf4373bbb -->

### What's Changed
#### 更新内容
* feat(界面): 支持简体中文和英语切换 by @sunpm in https://github.com/sunpm/codex-quota/pull/67
* 支持记录补价、筛选用量导出、子代理拆分与 Antigravity 目录导入 by @sunpm in https://github.com/sunpm/codex-quota/pull/68


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.28.6...v0.29.0

## [0.28.6](https://github.com/sunpm/codex-quota/releases/tag/v0.28.6)

<!-- Release notes generated using configuration in .github/release.yml at 26ff91de8b18c7200a3d00d49003dcabe18f789e -->

### What's Changed
#### 更新内容
* fix(额度): 隐藏无采样的趋势图并标明跨日时间 by @sunpm in https://github.com/sunpm/codex-quota/pull/66


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.28.5...v0.28.6

## [0.28.5](https://github.com/sunpm/codex-quota/releases/tag/v0.28.5)

<!-- Release notes generated using configuration in .github/release.yml at c3e1920f3affa66fb85a6ac02a546c04258e6174 -->

### What's Changed
#### 更新内容
* 修正 Codex 压缩和分支用量，增加周额度刻度与 Antigravity 路径支持 by @sunpm in https://github.com/sunpm/codex-quota/pull/65


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.28.4...v0.28.5

## [0.28.4](https://github.com/sunpm/codex-quota/releases/tag/v0.28.4)

<!-- Release notes generated using configuration in .github/release.yml at 7b1edbd9bc27e78db6b243b80494d999017b5f1a -->

### What's Changed
#### 更新内容
* feat(桌面): 打开窗口时检查更新，迁移应用标识并保留设置与用量历史 by @sunpm in https://github.com/sunpm/codex-quota/pull/64


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.28.3...v0.28.4

## [0.28.3](https://github.com/sunpm/codex-quota/releases/tag/v0.28.3)

<!-- Release notes generated using configuration in .github/release.yml at c78254e5641845dc6a10c5ada196788b9534bfc5 -->

### What's Changed
#### 更新内容
* fix(额度): 修复 Antigravity 误报需要登录 by @sunpm in https://github.com/sunpm/codex-quota/pull/62
* fix(用量): 标明费用计价范围并修正无效日期的读数 by @sunpm in https://github.com/sunpm/codex-quota/pull/63


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.28.2...v0.28.3

## [0.28.2](https://github.com/sunpm/codex-quota/releases/tag/v0.28.2)

<!-- Release notes generated using configuration in .github/release.yml at 4caf3a8255b21d59fd97acbbd524be4475b0e382 -->

### What's Changed
#### 更新内容
* feat(用量): 在模型表并列展示 Tokens 和费用占比 by @sunpm in https://github.com/sunpm/codex-quota/pull/59
* docs(设计): 重写桌面界面设计规范并同步组件示例 by @sunpm in https://github.com/sunpm/codex-quota/pull/60
* fix(用量): 降低额度刷新与历史扫描的内存占用 by @sunpm in https://github.com/sunpm/codex-quota/pull/61


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.28.1...v0.28.2

## [0.28.1](https://github.com/sunpm/codex-quota/releases/tag/v0.28.1)

<!-- Release notes generated using configuration in .github/release.yml at d3b26728b4989a58c317e97d50dcb625352fe6d7 -->

### What's Changed
#### 更新内容
* fix: 精简数字动画并自动刷新官方定价 by @sunpm in https://github.com/sunpm/codex-quota/pull/57
* fix(macos): 让 ⌘W 优先关闭最上层弹窗 by @sunpm in https://github.com/sunpm/codex-quota/pull/58


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.28.0...v0.28.1

## [0.28.0](https://github.com/sunpm/codex-quota/releases/tag/v0.28.0)

<!-- Release notes generated using configuration in .github/release.yml at 864e6ad37311608f7c7ebb66b090be6835856b7b -->

### What's Changed
#### 更新内容
* feat(ui): 优化用量汇总卡片并支持数字滚动动画 by @sunpm in https://github.com/sunpm/codex-quota/pull/56


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.27.0...v0.28.0

## [0.27.0](https://github.com/sunpm/codex-quota/releases/tag/v0.27.0)

<!-- Release notes generated using configuration in .github/release.yml at 94eb9035a0c461e0657580cfc133be6739132f76 -->

### What's Changed
#### 更新内容
* feat(usage): 展示用量峰值来源、当前时刻与汇总占比 by @sunpm in https://github.com/sunpm/codex-quota/pull/55
* fix(ui): 保留自动更新提示并合并托盘额度信息 by @sunpm in https://github.com/sunpm/codex-quota/pull/54


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.26.1...v0.27.0

## [0.26.1](https://github.com/sunpm/codex-quota/releases/tag/v0.26.1)

<!-- Release notes generated using configuration in .github/release.yml at 460f38e9c79b7d4ef3c0e775f60e5e9a42df51ba -->

### What's Changed
#### 更新内容
* fix(ui): 修复额度展示、分页与全年热力图 by @sunpm in https://github.com/sunpm/codex-quota/pull/53


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.26.0...v0.26.1

## [0.26.0](https://github.com/sunpm/codex-quota/releases/tag/v0.26.0)

<!-- Release notes generated using configuration in .github/release.yml at fb0ec1b52fc099a4ad110fd5eb8b3540ff41440e -->

### What's Changed
#### 更新内容
* fix(updates): 修复自动更新提示并展示更新说明 by @sunpm in https://github.com/sunpm/codex-quota/pull/49
* refactor(release): 接入共享 Tauri 发布流程 by @sunpm in https://github.com/sunpm/codex-quota/pull/50
* fix(quota): 修复反重力单额度分组排列 by @sunpm in https://github.com/sunpm/codex-quota/pull/51
* feat: 支持精确时间筛选、图表明细跳转与低额度提醒 by @sunpm in https://github.com/sunpm/codex-quota/pull/52


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.25.8...v0.26.0

## [0.25.9](https://github.com/sunpm/codex-quota/releases/tag/v0.25.9)

<!-- Release notes generated using configuration in .github/release.yml at 2d6cbb8c070fb67f2b58d6eb6ab37b3420a20bac -->

### What's Changed
#### 更新内容
* fix(updates): 修复自动更新提示并展示更新说明 by @sunpm in https://github.com/sunpm/codex-quota/pull/49
* refactor(release): 接入共享 Tauri 发布流程 by @sunpm in https://github.com/sunpm/codex-quota/pull/50
* fix(quota): 修复反重力单额度分组排列 by @sunpm in https://github.com/sunpm/codex-quota/pull/51
* feat: 支持精确时间筛选、图表明细跳转与低额度提醒 by @sunpm in https://github.com/sunpm/codex-quota/pull/52


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.25.8...v0.25.9

## [0.25.8](https://github.com/sunpm/codex-quota/releases/tag/v0.25.8)

<!-- Release notes generated using configuration in .github/release.yml at 5f8a5db65c1f04cbe3bfd7a2e0b317b15fc4474b -->

### What's Changed
#### 更新内容
* feat: 优化额度筛选、托盘展示与公开重置动态 by @sunpm in https://github.com/sunpm/codex-quota/pull/48


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.25.7...v0.25.8

## [0.25.7](https://github.com/sunpm/codex-quota/releases/tag/v0.25.7)

<!-- Release notes generated using configuration in .github/release.yml at 7f906ccdb593c2cebb826fced65f925c5d96fe88 -->

### What's Changed
#### 更新内容
* feat(tray): 拆分 Codex 与 Antigravity 独立状态项 by @sunpm in https://github.com/sunpm/codex-quota/pull/47


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.25.6...v0.25.7

## [0.25.6](https://github.com/sunpm/codex-quota/releases/tag/v0.25.6)

<!-- Release notes generated using configuration in .github/release.yml at 13ee828bc4cac1328a3644cb67377c046fdc953d -->

### What's Changed
#### 更新内容
* feat(usage): 接入 Antigravity 本地用量分析 by @sunpm in https://github.com/sunpm/codex-quota/pull/46


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.25.5...v0.25.6

## [0.25.5](https://github.com/sunpm/codex-quota/releases/tag/v0.25.5)

<!-- Release notes generated using configuration in .github/release.yml at 575f53912a4f3d31db6ee272482724ccee3c0a2b -->

### What's Changed
#### 更新内容
* feat(antigravity): 增加额度监测与公开重置动态 by @sunpm in https://github.com/sunpm/codex-quota/pull/44
* fix(antigravity): 隐藏未就绪的额度卡片 by @sunpm in https://github.com/sunpm/codex-quota/pull/45


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.25.4...v0.25.5

## [0.25.4](https://github.com/sunpm/codex-quota/releases/tag/v0.25.4)

<!-- Release notes generated using configuration in .github/release.yml at 34975b8c875c5c415472afa3dd3ad25996ebab9f -->

### What's Changed
#### 更新内容
* fix(ui): 修复菜单栏图标裁切并精简用量涨跌展示 by @sunpm in https://github.com/sunpm/codex-quota/pull/42
* chore(deps): 放宽 pnpm 与依赖版本范围并同步 CI by @sunpm in https://github.com/sunpm/codex-quota/pull/43


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.25.3...v0.25.4

## [0.25.3](https://github.com/sunpm/codex-quota/releases/tag/v0.25.3)

<!-- Release notes generated using configuration in .github/release.yml at 8f63c9f87ccce4db1a53dda1f23c77999be7d96a -->

### What's Changed
#### 更新内容
* fix(ui): 完善用量筛选与未定价展示 by @sunpm in https://github.com/sunpm/codex-quota/pull/40
* feat(release): 接入手动发布并统一版本与变更日志 by @sunpm in https://github.com/sunpm/codex-quota/pull/41


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.25.1...v0.25.3

## [0.25.2](https://github.com/sunpm/codex-quota/releases/tag/v0.25.2)

<!-- Release notes generated using configuration in .github/release.yml at v0.25.2 -->

### What's Changed
#### 更新内容
* fix(ui): 完善用量筛选与未定价展示 by @sunpm in https://github.com/sunpm/codex-quota/pull/40


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.25.1...v0.25.2

## [0.25.1](https://github.com/sunpm/codex-quota/releases/tag/v0.25.1)

<!-- Release notes generated using configuration in .github/release.yml at v0.25.1 -->

### What's Changed
#### 更新内容
* fix(desktop): 完善用量展示并清理旧 Swift 实现 by @sunpm in https://github.com/sunpm/codex-quota/pull/39


**Full Changelog**: https://github.com/sunpm/codex-quota/compare/v0.25.0...v0.25.1

## [0.25.0](https://github.com/sunpm/codex-quota/releases/tag/v0.25.0)

- 合并对话和项目为“明细”页，共用筛选条件，并在重新打开应用后恢复视图与筛选状态。
- 显示完整 Tokens 数字，统一选择控件与焦点样式，修正键盘调宽和页面滚动复位。
- 根据剩余时间显示额度倒计时状态，并为最早到期的有效重置卡增加倒计时。
- 保留额度趋势的独立采样点，空白时段显示“无采样”；补齐同期增减量与图表双指标提示。
- 完善系统通知样式识别和持续提醒引导。
- 正确渲染更新说明中的注释与折叠内容；统计范围说明支持点击与键盘操作。
- 精简新用户入门说明，分离使用、开发与版本历史文档，补充随外观切换的浅深色界面截图。

## [0.24.0](https://github.com/sunpm/codex-quota/releases/tag/v0.24.0)

- 为重置卡到期和额度重置分别配置多个提前提醒时间，并跨重启去重。
- 合并错过的提醒时间点，关闭提醒期间继续更新观测状态。
- 默认额度刷新间隔调整为 1 分钟，完善提醒设置的键盘与焦点操作。

## [0.23.1](https://github.com/sunpm/codex-quota/releases/tag/v0.23.1)

- 修正缺价费用占比和旧历史计费档位标记，自动补全日志模型的定价入口。
- 恢复高消耗对话、完整分组汇总与详情上下文，支持精确费用提示和列宽调整。
- 补齐菜单栏、窗口恢复、macOS 菜单与图标，以及重置动态和到期状态展示。
- 统一 Markdown 更新说明与首次展示流程，向各平台安装包嵌入同一份版本说明。

## [0.23.0](https://github.com/sunpm/codex-quota/releases/tag/v0.23.0)

- 从 Swift 迁移至 Tauri、Vue 和 Rust，支持 macOS Apple Silicon、Intel 与 Windows x64。
- 保留 Codex 监测、用量分析和历史兼容，统一主窗口、托盘、设置与更新交互。
- 改用 Tauri 签名更新包，统一三平台构建、更新清单和校验值。
- 修复更新清单缺失时的版本检查、macOS 通知发送和图表空白，优化侧栏与多选设置。

从旧 Swift / Sparkle 版本升级时，需退出旧应用并手动安装一次跨平台版本。macOS 保留原 Bundle ID、数据目录和偏好，后续使用 Tauri 应用内更新；详见 [迁移说明](docs/updating.md#从-swift--sparkle-版本迁移)。

## [0.23.0-beta.1](https://github.com/sunpm/codex-quota/releases/tag/v0.23.0-beta.1)

- 提供 Tauri 跨平台桌面预发布版本，统一布局、构建和发布说明。
- 修复手动打包和 Windows 编译，配置独立的更新签名。

## [0.21.2](https://github.com/sunpm/codex-quota/releases/tag/v0.21.2)

- 使用嵌入式侧栏，保留分隔线和调宽布局。
- 手动检查更新后以原生弹窗反馈结果，后台检查保持静默。

## [0.21.1](https://github.com/sunpm/codex-quota/releases/tag/v0.21.1)

- 复用未变化的费用和按日汇总，减少重复统计。
- 增量读取追加日志，文件截断或替换后重新解析，保留去重和请求计时口径。

## [0.21.0](https://github.com/sunpm/codex-quota/releases/tag/v0.21.0)

- 支持拖动侧栏与内容区之间的分隔线调整宽度。

## [0.20.0](https://github.com/sunpm/codex-quota/releases/tag/v0.20.0)

- 将今日用量移至侧栏底部，支持多选指标或全部隐藏。

## [0.19.0](https://github.com/sunpm/codex-quota/releases/tag/v0.19.0)

- 增加侧栏今日指标、可配置明细列及日志耗时与首字时间估算。
- 优化表格、费用提示和图表时间轴与悬停交互。

## [0.18.0](https://github.com/sunpm/codex-quota/releases/tag/v0.18.0)

- 在软件更新区域展示新版 Markdown 说明，并嵌入双架构更新清单。
- 支持刷新间隔预设和自定义浮层。

## [0.17.1](https://github.com/sunpm/codex-quota/releases/tag/v0.17.1)

- 优化设置分组和按钮对齐，将模型定价移入独立管理面板。
- 统一侧栏图标，移除窗口重新获得焦点时的重复日志扫描。

## [0.17.0](https://github.com/sunpm/codex-quota/releases/tag/v0.17.0)

- 展示重置卡数量与到期明细，支持提前 24 小时提醒和跨重启去重。
- 统一按钮与设置分组，固定更新检查区域布局。

## [0.16.0](https://github.com/sunpm/codex-quota/releases/tag/v0.16.0)

- 接入 Sparkle 应用内更新，经用户确认后下载、验签、安装并重启。
- 生成双架构签名更新清单，完整上传附件后再公开发布。
- 精简额度页，重组监测设置并增加动画开关。

## [0.15.2](https://github.com/sunpm/codex-quota/releases/tag/v0.15.2)

- 将应用统一更名为 Codex Quota，保留原应用标识、配置键与历史目录。
- 固定安装包文件名，更新仓库与下载链接并兼容旧附件命名。

## [0.15.1](https://github.com/sunpm/codex-quota/releases/tag/v0.15.1)

- 统一菜单栏图标与原生菜单入口，提供打开面板和退出操作。
- 精简用量与设置中的重复提示，更新界面截图。

## [0.15.0](https://github.com/sunpm/codex-quota/releases/tag/v0.15.0)

- 增加最近 24 小时和 7 天额度趋势，重置或采样中断时断开曲线。
- 支持配置并保存额度刷新间隔，缩短导航选中动画。

## [0.14.0](https://github.com/sunpm/codex-quota/releases/tag/v0.14.0)

- 优化用量筛选、日期浮层、表格布局和选中动画。
- 减少分组与排行的重复计算，避免路径名称解析访问文件系统。

## [0.13.1](https://github.com/sunpm/codex-quota/releases/tag/v0.13.1)

- 避免离线窗口检查显示 Dock 图标或抢占焦点。

## [0.13.0](https://github.com/sunpm/codex-quota/releases/tag/v0.13.0)

- 聚焦 Codex，移除其他服务接入与界面，保留旧历史和自定义价格兼容。
- 优化用量层级、表格和对话识别，采用原生控件并保留旧系统回退。
- 随安装包保存更新说明，在每个版本首次打开时展示。

## [0.12.0](https://github.com/sunpm/codex-quota/releases/tag/v0.12.0)

- 默认启动时及约每 24 小时自动检查正式版更新，支持关闭自动检查。
- 关闭主窗口后继续后台运行，从菜单栏重新打开同一窗口。
- 从最近成功发布的正式版累计生成更新说明。

## [0.11.0](https://github.com/sunpm/codex-quota/releases/tag/v0.11.0)

- 增加正式版更新检查、版本说明和按 Mac 架构匹配的下载入口。
- 补充首次打开被 macOS 阻止时的操作指引。

## [0.10.1](https://github.com/sunpm/codex-quota/releases/tag/v0.10.1)

- 优化额度与时间信息层级，统一用量筛选和原生汇总表格。

## [0.10.0](https://github.com/sunpm/codex-quota/releases/tag/v0.10.0)

- 接入 AIHOT 公开重置动态及独立通知，保留个人额度恢复逻辑。
- 修复原地构建后 Finder 图标未刷新的问题。

## [0.9.0](https://github.com/sunpm/codex-quota/releases/tag/v0.9.0)

- 支持压缩日志和已采集用量历史持久化。
- 将 Codex 分段用量归入原对话，并修正已有历史的会话归属。
- 增加 Cursor 账号用量历史与 Antigravity 本地用量统计。

## [0.8.2](https://github.com/sunpm/codex-quota/releases/tag/v0.8.2)

- 将应用和通知的系统显示名称统一为 Codex Quota Dock。

## [0.8.1](https://github.com/sunpm/codex-quota/releases/tag/v0.8.1)

- 增加对话用量明细、速度档位拆分、小时趋势和同期比较。
- 按主仓库归并 worktree 用量，保留原始工作目录。
- 增加持续通知引导和浅深色图标。

## [0.8.0](https://github.com/sunpm/codex-quota/releases/tag/v0.8.0) / [0.7.1](https://github.com/sunpm/codex-quota/releases/tag/v0.7.1)

- 两个标签对应同一源码提交，分别提供 Apple Silicon 与 Intel DMG 安装包及校验值。

## [0.7.0](https://github.com/sunpm/codex-quota/releases/tag/v0.7.0)

- 提供 Codex 额度监测、重置倒计时、恢复通知和菜单栏控制面板。
- 支持当时的多服务额度监测，以及 Codex 与 Claude Code 本地用量统计。
- 增加模型定价、费用估算、日期筛选和 53 周热力图。
- 配置标签发布、通用 Mac 应用构建与自动生成发布说明。

# 项目协作规则

本文适用于整个仓库。部分约定参考 [cc-bar 的 Agent Guide](https://github.com/nanvon/cc-bar/blob/main/AGENTS.md)，已按本项目结构和用户约定调整；不要直接套用参考项目的 Xcode 工程、配色或发布流程。

## 协作与授权

- 始终用中文沟通，文本文件使用 UTF-8；代码、命令、路径和必要专有名词保留原样。
- 以可靠、清晰、可维护为目标，分析与验证深度匹配任务复杂度和风险。输出结论、依据、必要推理摘要与不确定性，不展示内部思维独白。
- 解释、诊断和审查默认只读；用户要求实施时，自主完成已授权的明确范围及适度验证。
- 修改前阅读相关实现、README 和公共组件；保持现有风格，只修改当前任务相关内容，不顺手重构。
- 保留工作区已有改动，不回滚、覆盖或清理非本次任务产生的内容。
- 只在缺少实质影响结果的信息或下一步超出授权时询问，不重复确认已有授权；等待时继续独立工作。
- 在为推测性或极低概率的竞态、安全边界增加复杂度前，先说明具体失败方式、发生可能性和维护成本，取得用户认可。
- 部署、发布、提交、推送、重写历史、给他人发消息、凭据处理和重要数据删除需有对应授权；普通代码修改不自动包含这些授权。
- 本地工作优先本地工具；仅按任务需要使用 MCP、Skill 或子 agent，遵守用户指定的模型路由。
- 行为、交互、接口、数据或配置变更同步更新相关文档；无需更新时在结果中说明原因。
- 完成后说明结果、验证和实际限制；阻塞时说明已完成部分及所需下一步，不伪称完成。

## 项目结构

- Codex 与 Antigravity 的桌面额度与本地用量分析应用，支持 macOS 13+（Apple Silicon / Intel）与 Windows x64；主窗口为主体，菜单栏 / 托盘可选。
- `src/`：Vue 3、TypeScript 与 shadcn-vue 界面，Vite 构建，Apache ECharts 按需加载图表。
- `site/`：Astro + Starlight 官网。使用文档、截图和安装说明取自 `docs/`，更新日志取自 `CHANGELOG.md`，互动示例复用 `src/` 的桌面前端。预览命令见 `docs/development.md`。
- `src-tauri/`：Rust 桌面入口、Codex / Antigravity 子进程、监测调度、系统集成、设置迁移与 Tauri updater。
- `crates/quota-core/`：额度、日志解析、增量扫描、历史、Decimal 定价与通知判定；保持与桌面运行时分离。
- 旧 Swift 应用、检查及打包脚本已移除，历史实现从 Git 历史查阅；`scripts/make-icon.swift` 仍用于当前应用图标生成。保留 Rust 中的 macOS 集成与旧数据迁移。
- `Resources/`：随包许可。`dependencies-LICENSES.txt` 由 `scripts/collect-licenses.mjs` 从锁定依赖生成，不能手工修改；当前图标资源位于 `src-tauri/icons/`。
- `scripts/test.sh`、`scripts/build.sh` / `scripts/build.mjs` 和 `scripts/package-dmg.sh`：验证、跨平台构建与 Mac 架构打包入口。前端产物在 `dist-web/`，用户安装包在 `dist/`，临时文件在 `work/`。
- 打包、更新与发布说明统一维护在 `docs/updating.md`，Release 固定提示源为 `docs/release-notes.md`，版本变更源为 `CHANGELOG.md`；旧版本的历史验收记录保存在 `docs/archive/`。

## 实现与界面

- 产品名为 `Codex Quota`，仓库为 `sunpm/codex-quota`，正式 Bundle ID 为 `local.codexquota.app`。从 `local.codexquotadock.app` 升级时导入界面偏好，沿用原配置键、`CodexQuotaDock` 数据目录与 Windows 安装记录。更新检查兼容旧附件名。
- 界面使用 Vue 3 + shadcn-vue，优先复用库内现有组件或通过官方 CLI 引入适用组件，先检查 size、variant、主题接口与组件组合，避免用大量手写 CSS 重新实现控件。简单交互优先使用组件库提供的原生封装；没有适用组件时再使用原生控件或必要的自定义实现。保持紧凑桌面风格、系统字体与浅深色适配；不添加无关装饰或大面积自造背景。
- 组件样式调整集中在主题层与调用层，生成组件通过源头或 CLI 更新，不手工改写。CSS 只补充必要的布局、尺寸和主题适配，不逐个堆叠覆盖规则。
- 聚焦使用边框变色和内侧 ring / 描边，保留清晰的键盘焦点，不增加控件外轮廓或改变高度。检查默认、聚焦、失焦及键盘操作，并与相邻控件对照；不要把焦点外扩当作布局错位来修正。
- 设置中的多选入口直接展示已选项目名称，不仅显示数量；空选时明确显示“不显示”。
- 百分比和倒计时使用等宽数字。额度状态色统一使用 `quotaColor`；品牌识别与额度状态分开。
- 额度与本地 Token、会话、项目及费用分析范围均为 Codex + Antigravity。不接入其他服务，不实现多账号管理或自动切换。其他旧服务历史保留存储，不参与新统计。
- Antigravity 额度监测默认关闭。来源由 `antigravity.quotaSource` 选择：IDE 只读本地已同步的模型额度，独立桌面 App 通过系统辅助功能读取已打开的模型额度面板，CLI 使用官方 `agy -p /usage --output-format json`。保留既有 `antigravity.cli.*` 监测偏好。各来源在内存中分别保留最后一次成功读数，不提取、复制或保存 Google 凭据。
- Antigravity 按来源明确提供的模型、分组和窗口展示，未知值保持未知。IDE 快照没有采样时间，重复读取不能推进变化时间；关闭独立 App 或模型面板后保留本次运行最后一次成功读数。不记录个人额度历史或触发个人额度恢复提醒。
- Antigravity 子进程单独禁用自动更新、禁止后台交互登录并限制运行时间；登录或兼容性问题需用户处理时停止自动重试。平台实现及最低 CLI 版本见 `docs/development.md`，不得将编译通过写成静默查询实机验收通过。
- 启动显示主窗口和 Dock 图标；关闭窗口继续后台监测，有菜单栏额度入口时隐藏 Dock 图标，否则保留 Dock 入口。重新打开复用同一窗口并恢复 Dock 图标；`⌘Q` 或菜单栏退出项彻底退出。菜单栏显示偏好与额度监测开关独立。
- 以接口实际返回值为准，缺失或无效额度不得补成 0% 使用量 / 100% 剩余。
- 网络失败保留上次成功快照和时间，并标明过期；两项服务分别维护监测、刷新、错误与菜单栏 / 托盘显示偏好，个人额度与 AIHOT 公开重置动态分别维护刷新和通知状态。
- 429 遵守限流及 `Retry-After`，手动刷新也不绕过服务端冷却时间。
- 倒计时本地计算，不靠每秒网络请求；后台刷新避免重入，睡眠暂停、唤醒恢复，退出清理本应用拥有的资源。
- 恢复通知依据真实观测值，不能由显示舍入或倒计时归零触发；维持按 Codex 账号、窗口去重及跨重启行为。
- 通知开关只控制提醒，关闭期间仍更新观测基线，避免重新开启时补发旧事件。
- 仅在启用额度监测时复用 Codex 登录态；凭据不输出到日志、错误、测试夹具或 UserDefaults，不改写 Codex 登录态。
- 用量分析只读 Codex 日志及 Antigravity CLI / 桌面端的本地 JSONL、SQLite；不依赖额度开关、运行中的界面或 hook。只统计来源确认的真实计数，缺失字段保持未知；Antigravity 输入不含缓存，输出已含思考。旧 .pb 不解密，旧版 Antigravity 历史保留但不自动纳入新统计，可从现存源文件重新导入。其他服务历史与价格继续保留但不展示。重新扫描与清除历史按所选服务处理，不删除源日志、其他服务记录或模型价格。
- macOS 和 Windows 的 OneDrive 用量同步默认关闭。每台设备在用户选定的目录下只写自己的 UTC 分钟、服务、模型汇总，读取其他设备已到达的分区。OneDrive 客户端负责传输，所选目录失效时提示重选。按来源设备及 UTC 月份替换较旧修订，读取失败的分区保留在该目录对应的本机缓存中。使用源设备逐条计价后的金额。所有设备范围共用于概览与侧栏，明细和 CSV 只读取本机历史。后台调度及数据格式见 `docs/development.md` 和 `docs/data/README.md`。
- 引用或改编外部代码、图标时保留来源和许可，并同步 `THIRD_PARTY_NOTICES.md` 与打包资源。
- 应用内更新由 Tauri updater 负责下载、验签、安装和重启，默认自动检查，安装必须由用户确认；公钥由构建环境注入，私钥仅用于发布签名。旧 Sparkle 版本需手动迁移一次，不将新更新包写入旧 appcast。多平台清单、独立密钥配置和发布约定见 `docs/updating.md`。

## 验证与打包

- 按风险选择必要验证；纯文案无需跑完整构建，跨模块或服务接入应做离线解析/状态测试及编译验证。
- 验证入口：`bash scripts/test.sh`；其中 `pnpm build` 执行 TypeScript 检查与前端构建，`cargo check --locked --manifest-path src-tauri/Cargo.toml` 检查桌面实现。编译检查不等于运行时行为测试。
- 本地打包使用 `bash scripts/build.sh`（PowerShell 用 `node scripts/build.mjs`），由锁定的 Tauri CLI 打包，不另拼签名 / 导出流程。Mac 包在 macOS 构建，Windows 包在 Windows 构建；构建成功不等于真实服务连接或系统交互已验收。
- 带凭据的真实服务验证需有相应授权；优先用不含隐私的响应夹具验证解析、去重、账号切换和开关行为。
- 人工验收按本次改动覆盖菜单栏 / 托盘、额度空态 / 错误态、设置持久化、系统通知及退出清理；没有环境或真实账号授权的平台、系统版本和架构明确列为未验收。
- 不直接替换 `/Applications` 中用户正在使用的安装；在 `dist/` 或临时目录检查产物。
- `.github/workflows/check.yml` 在日常提交 / PR 编译 Mac 双架构和 Windows x64，普通 PR 合并不发版。`pnpm release <版本>` 是手动发布入口：按最近正式版生成 GitHub 原生变更说明写入 CHANGELOG，同步 package/Cargo 版本与锁文件，经检查和终端确认后提交并推送标签。Tauri 配置与网页预览读取 `package.json` 版本，构建必须校验标签与源码一致，不用临时版本覆盖。
- `release.yml` 固定完整提交 SHA 调用 `sunpm/tauri-release-workflows` 的共享 Tauri 工作流；通用编排、CHANGELOG 提取和产物汇总在共享仓库维护，本项目保留版本准备、构建脚本、安装提示、签名密钥和 Releases。构建脚本接收共享的 `RELEASE_NOTES_FILE`，兼容原 `CODEX_QUOTA_RELEASE_NOTES_FILE`。手动运行只生成三平台安装包 artifacts；版本标签推送后从 CHANGELOG 提取说明并生成签名包，汇总安装包、签名、`latest.json` 与 SHA256 后才公开 Release。统一构建入口通过 Tauri 执行一次前端构建和锁定依赖的 Rust 编译，不在 CI 发布流程中预先重复编译。预发布不替换 latest。推送版本标签即触发发布，仍需用户对应授权；实现发布脚本不等于授权执行发布。

## Git 提交规范

- 提交使用中文，必须包含 title 和 body，中间空一行。
- Title 使用 `type(scope): 改动摘要`，scope 可省略；type 按实际改动选择 feat、fix、refactor、docs、test、chore 等。
- Body 默认 2–4 条，按最终 diff 说明关键改动、行为和必要原因，不记录操作流水账或逐个罗列文件。
- 不包含项目 ID、账号、邮箱、本地绝对路径、内部链接、凭据等隐私或内部环境信息。
- 验证与环境限制默认写在回复中，仅在影响代码使用和维护时写入 body。
- 提交和推送都需要用户授权，普通修改请求不包含此授权。

# 开发与构建

[返回 README](../README.md)

当前实现使用 Tauri 2、Vue 3、Rust、TypeScript、Vite、Apache ECharts 和 shadcn-vue。

## 构建要求

| 项目 | 要求 |
| --- | --- |
| Node.js | 22.12+ |
| pnpm | `package.json` 中 `engines.pnpm` 指定的范围：`>=12.11.2 <13` |
| Rust | stable，至少 1.90 |
| macOS | Xcode Command Line Tools |
| Windows | Visual Studio C++ Build Tools、Windows SDK；执行 `.sh` 入口时需要 Git Bash |

平台依赖安装方法见 [Tauri 官方说明](https://v2.tauri.app/start/prerequisites/)。以下命令均在仓库根目录执行。

pnpm 使用兼容版本范围，不自动切换到某个补丁版本；`Check` 和 `Release` 从同一个 `engines.pnpm` 字段读取安装范围。普通稳定依赖沿用 `^`，允许兼容的次版本和补丁更新；`@pmun/utils`、DOMPurify 与 Markdown 解析器采用 `~`，只允许当前次版本内的补丁更新。Rust 依赖继续沿用现有兼容范围。

`pnpm-lock.yaml` 和 `Cargo.lock` 继续记录实际解析版本，日常安装和 CI 保留 `--frozen-lockfile` / `--locked`。范围放宽不会让每次构建自动升级依赖；有意升级时使用包管理器更新锁文件，审阅差异并通过现有检查后一起提交。

## 启动开发环境

```sh
pnpm install --frozen-lockfile
pnpm tauri dev
```

只预览前端：

```sh
pnpm dev
```

浏览器不能访问桌面进程与本机数据。显式加 `?preview` 可查看标注为离线预览的匿名示例，不会连接真实 Codex 或 Antigravity。用量预览包含有标题 / 无标题记录及预先计算的普通、Fast 长上下文、缺价费用样例，只用于显示和交互验收，不替代 Rust 计价或本机标题读取的实机验证。

`?preview&antigravity=weekly-only` 提供两个模型组各一项周额度的离线场景，用于检查普通身份的额度排列；默认预览保留多额度与单额度组混合的场景。

默认 Codex 预览包含跨越正常、预警和耗尽状态的历史曲线、重置后的采样断线，以及三张到期时间不同的重置卡，可检查分段颜色和各卡独立倒计时。切换到「7 天」核对每日消耗，示例包含跨零点的增量、同日多次重置、确认无消耗和缺少采样的日期。

在 `?preview&page=quota` 后追加 `&quota=reset` 查看已到重置时间的 5 小时窗口，点击刷新可模拟读到下一轮额度。`&quota=limited` 让该窗口在 6 秒后到期，18 秒后解除刷新限制。`&quota=stale` 仅模拟普通网络错误，可立即重试。使用 `&antigravity=reset` 检查最低余量排除到期模型，`&antigravity=limited` 检查 CLI 首次读取受限时的提示与设置按钮。

在 `?preview&page=quota` 后追加 `&cards=none`、`single`、`simultaneous`、`later`、`expired` 或 `partial`，分别查看零张、单张、同刻到期、超过一天、已到期和部分未知的示例。悬浮面板支持相同参数。

`?preview&popover=1&quota=account` 展示同时有额度窗口、长积分余额和个人支出限额的账户，包含 100% 和个位数余量及未知重置时间。[浅色面板](images/tray.png) · [深色面板](images/tray-dark.png) · [原生小组件可行性评估](archive/desktop-widgets.md)

用量扫描仅将当前 `sessions` 中能从日志头确认的非子代理线程 UUID 放入内存跳转集合。桌面命令按该集合核对后，通过系统打开 [Codex 本机对话链接](https://learn.chatgpt.com/docs/reference/commands#supported-links)。返回成功只代表系统接受了请求。浏览器示例中的今日对话可体验复制，无法调用客户端。

`?preview&quota=weekly-only` 展示 Codex 七天额度及对应趋势。`?preview&quota=individual-limit` 展示仅提供个人支出限额的账号。`?preview&popover=1` 展示菜单栏 / 托盘悬浮统计面板（支持深浅色背景切换）。默认预览中可点击额度曲线的上升区段，检查同期 Codex 记录及返回路径。

应用版本以 `package.json` 为准，Tauri 配置与网页预览直接读取该字段。正式发版使用 `pnpm release <版本>` 同步 Cargo 版本、锁文件和 CHANGELOG；普通 PR 无需递增版本，也不会触发发布。操作步骤见 [手动发布](updating.md#手动发布)。

原生窗口离线验收需同时开启预览模式并使用新的空数据目录：

```sh
CODEX_QUOTA_PREVIEW=1 CODEX_QUOTA_DATA_DIR="$PWD/work/native-preview" pnpm tauri dev
```

`CODEX_QUOTA_PREVIEW` 停止监测和日志扫描，`CODEX_QUOTA_DATA_DIR` 隔离设置与历史并跳过旧偏好导入，两者配合避免读取真实账号或历史。验收结束后退出应用并删除本次临时目录；正常启动不设置这两个变量。

将上述命令中的 `CODEX_QUOTA_PREVIEW=1` 换为 `CODEX_QUOTA_PREVIEW=reset`，可在独立预览中观察 Codex 5 小时窗口在启动 30 秒后隐藏余量，周额度仍显示 62%，60 秒后解除刷新限制。此场景仅模拟界面时间变化，未发起真实额度请求。

同时设置这两个变量时，新的空目录默认启用两项匿名额度样例。Codex 显示 85% 和 62%，Antigravity CLI 的 5 小时最低值来自 Claude / GPT（75%），周最低值来自 Argon（68%）。在设置中将来源切换到 IDE 可查看无窗口类型的 78%，切换到桌面 App 可查看仅周额度的 100%。再次启动沿用隔离目录内的偏好。正式版正在运行时，可在上述命令末尾加 `--config '{"identifier":"local.codexquota.traypreview"}'`，为预览使用独立应用标识。

在 macOS 上依次检查两项额度显示、任一单项和全部隐藏。在「用量与定价」中分别勾选和取消菜单栏今日用量的 Token 和估算费用，示例为 128 万和 $6.35。仅显示用量时点击应打开「用量」页。默认关窗后仅在有菜单栏入口时隐藏 Dock 图标，关闭「关闭窗口后隐藏程序坞图标」后应始终保留图标。重新打开应恢复同一窗口和 Dock 图标。确认 ⌘Q 默认退出，开启「⌘Q 仅关闭窗口」后只关闭主窗口，应用菜单和菜单栏右键菜单仍可退出。重启核对两项偏好。

macOS 27 起，AppKit 默认可能隐藏菜单图像。托盘菜单创建后，在主线程为带进度条的菜单项设置 `preferredImageVisibility` 为可见。右键打开菜单，核对 Codex 与 Antigravity 的进度条及剩余百分比。

点击双行区域两端，检查切换服务后固定、取消固定、失焦、Esc 和重启恢复。在面板的额度行上悬停，核对最低值来源与重置时间。右键点击菜单栏入口，核对分组、进度条和倒计时。分别在浅深色、选中和外接屏幕上检查清晰度、对齐与系统着色。Windows 需在原生环境检查两个独立图标、悬停提示及各自的面板入口。

macOS 与 Windows 共用 `node scripts/build.mjs`，安装包输出到 `dist/`。构建依赖、架构参数、产物名称和 CI 打包入口统一维护在 [打包、更新与发布](updating.md#本地打包)。

最小验证：

```sh
bash scripts/test.sh
```

`scripts/test.sh` 先运行 Codex 额度恢复回归测试，再执行 `pnpm build`（TypeScript 检查与 Vite 构建）和 `cargo check --locked`。Windows 可在 Git Bash 执行此入口，PowerShell 命令见 [验证说明](updating.md#验证)。`.github/workflows/check.yml` 在 PR 和推送到 `main` 时运行测试和编译检查。Apple Silicon 和 Intel 分别使用 `macos-15` 和 `macos-15-intel`，Windows x64 使用 `windows-latest`。

单独运行 [额度恢复回归测试](../crates/quota-core/tests/quota_recovery.rs) 可离线检查实时截止时间、趋势分段、旧周期过滤、通知去重和中断后的日志与重置卡判断。测试直接调用 `quota-core`，无需登录，也不会发送系统通知。

```sh
cargo test --locked --manifest-path src-tauri/Cargo.toml -p quota-core --test quota_recovery
```

Codex 额度窗口保留服务返回的最新有效截止时间。历史采样按周期归一化截止时间，用于趋势和提醒去重。若旧请求在新周期起点后才返回，结合起点前同一周期的用量判断是否发生回落。

中断后若已用比例没有下降，`quota_log.rs` 只查找 `account_scoped` 为真、`creator_account_id` 指纹匹配且额度组、槽位、窗口时长一致的 `token_count` 读数。实时读数和日志各自推算的窗口起点都须晚于中断前的采样，且不晚于日志时间。取最早能确认用量回落的读数补入趋势，不补发通知。

重置卡仅辅助判断 Codex 主额度组的 5 小时和 7 天窗口。已知可用卡转为 `redeemed`，或两次明细均完整、明确未到期的卡消失且可用总数减少，才视为兑换证据。缺失明细、卡片过期或仅有总数变化均不足以确认重置。

新增依赖后按既有流程运行 `node scripts/collect-licenses.mjs` 重新生成随包许可。

语言偏好保存在 `appearance.language`，可取 `system`、`zh-CN` 或 `en`。桌面快照用 `systemLanguage` 提供原生系统语言，浏览器预览读取浏览器语言。中文映射到简体中文，其他语言回退英语。Vue 界面文案维护在 `src/locales/`，应用自有诊断的英文译文由前端和 Rust 托盘共用 `backend.json`。

生产入口为 `src/`、`src-tauri/`、`crates/quota-core/`。旧 Swift 应用、测试和打包工具已移除，历史源码与验收记录见 [Swift / Sparkle 归档](archive/updating-sparkle.md)。当前 macOS 系统集成与旧数据迁移仍由 Rust 实现，图标生成脚本继续保留。

## 本地用量存储与查询

桌面端的用量历史保存在 `CodexQuotaDock/usage.sqlite3`。建表与版本管理见 `crates/quota-core/src/usage_schema.sql` 和 `usage_db.rs`。首次建库时，`usage_migration.rs` 流式遍历旧 JSON 的 `records` 映射，保留稳定 ID，将受支持记录的 Swift 纪元日期加上 978307200 秒转换到 Unix 纪元。兼容记录和未知顶层元数据分别保存在 `legacy_records` 和 `legacy_metadata`。应用核对支持的记录数及兼容记录数后，将数据和 `user_version` 一起提交。失败时整次迁移回滚，旧 JSON 原样保留，下次打开数据库时重试。清除历史不会重置迁移版本。[数据位置、备份与恢复](data/README.md#备份与恢复)

数据库版本 2 新增可空的 `reasoning_effort` 列。从版本 1 升级时仅清除 Codex 扫描断点，下次扫描从现存源日志补录缺失的思考强度并重新核对计时。Codex 按请求读取强度，缺失时使用当前轮次的 `turn_context.effort` 或线程设置中的 `reasoning_effort`。没有源日志的历史记录保留。

`usage_records` 按列保存 Token、报告状态、档位、计时与费用。写入或修正记录时通过 `price_record_breakdown` 计算金额，费用合计和分项都以十进制 TEXT 保存，未定价存为 NULL。聚合与金额排序使用基于 Rust Decimal 的 `decimal_sum` 和 `decimal` 排序规则。价格变更时，比较每个已用模型在新旧目录中实际匹配的价格，涵盖别名，在同一写事务内逐条重算受影响的记录并更新价格快照。

用量页通过 `get_usage_page` 在汇总时统计未定价记录的已知 Token 数。展开计价覆盖率后，`get_unpriced_models` 按当前范围读取费用为 NULL 的记录，使用同一读事务中的价格快照和 `price_record_breakdown` 确定每条记录的主因，按原因、服务和模型汇总。查看对应记录时先限定服务和模型，再由 Rust 按原因筛选 ID，SQLite 对匹配记录统计、排序和分页。

`scan_sources` 保存来源指纹及解析进度。`LocalUsageReader` 按断点续读追加的 Codex 普通日志，保留模型、档位、累计计数签名、请求计时和最后完整行的位置。被替换、截断或重写的文件重新解析。旧式 fork 根据关联副本核对重放前缀，continuation 沿用线程归属。普通文件的用量与断点按批提交，单个文件的记录和断点在同一事务内生效。首次扫描从 SQLite 加载 Codex 断点，后续扫描在内存中复用每个文件的解析进度。清除历史、重扫、读取失败或重新核对旧式分支后，从数据库重新加载对应进度。

Codex 以配对的 `token_usage_record` 作为响应结束时间，取首个思考或回复项的 `started_at_ms` 推算首字。单次响应短于 100 毫秒、长于 1 小时，或起点、输出项和响应结束之间出现超过 5 分钟的无输出空档时，舍弃该次计时。单项已记录的生成时长不计入空档。重扫时只有明确不可靠的时间才清空，无法重建起点时保留原有计时。

性能排行和按记录明细通过 `afterFirst` 选择测速口径。默认 `false` 使用完整响应时长，`true` 扣除首字时间且只支持 Codex。详情弹窗和对话分析不传该字段，Codex 按首字后时长计算。Antigravity 的输出计数和完整响应时长均含隐藏思考，速度分母为原生首字时长与流式时长之和。排行、低速筛选、CSV、单条速度与 SQLite 排序共用 `quota-core` 的 `output_speed`。查询结果通过 `speed` 返回每秒输出 Token 数，缺失时为 `null`。对话按当前筛选中有效请求的速度计算中位数。[计时范围](analysis/README.md#搜索明细与核对费用)

Antigravity 按会话比较 JSONL、原生数据库和 WAL 的文件状态。任一副本变化时，重新合并该会话各来源的步骤和生成记录，将修正和新的扫描进度一起提交。目录导入使用独立事务写入新会话及导入时间，保留重叠和歧义会话的原有记录。重新扫描仅使所选服务的进度失效。清除历史事务还删除该服务的明细、兼容记录、导入或重放状态，并回收不再被引用的项目映射。

项目根目录映射保存在 `project_roots`。用量未变化时，扫描器复用项目清单、记录数、最早记录时间、服务与模型清单及 Codex 会话 ID，仍核对工作树归属、本机线程和父子关系。每次扫描都更新扫描时间、文件数和警告。

会话标题由 `src-tauri/src/session_titles.rs` 只读获取，仅在内存中关联用量记录。`session_index.jsonl` 的文件标识、大小和修改时间未变时复用解析结果。扫描时独立检查 `config.toml`、`state_5.sqlite` 及其 WAL，标题变化可单独触发明细刷新。自定义数据库目录从 TOML 配置或环境变量解析。应用不把消息正文、思考内容或登录凭据写入用量库。

桌面端冷启动进入「额度」。`app-state` 和状态命令只在 `usage` 中传递扫描状态、记录数和明细版本号。今日侧栏按服务和本地日界线调用 `get_usage_today`，macOS 菜单栏启用今日用量后，后台按本地午夜和用量版本复用全部服务的同一查询结果，随扫描、重新计价和跨日更新。价格列表打开时通过 `get_usage_models` 读取使用次数和未定价次数。菜单栏面板在首次点击时创建，初始化完成后显示，平时收起后复用，关闭全部菜单栏或托盘入口时销毁。面板可见时通过 `get_usage_tray` 获取滚动 24 小时、近 30 个自然日、累计及每日统计，按分钟、服务、日期、版本和重新打开刷新。每日分桶使用前端传入的 371 个本地午夜时间戳，包含今天。

常规读写使用 bundled SQLite 和 WAL，桌面命令在后台线程复用独立的只读连接。桌面快照的 `usage.services` 取自全部用量记录的服务与模型清单，不受当前日期和分页影响。「用量」与「明细」通过 `get_usage_page` 在同一读事务内取得完整筛选范围的汇总及排序后的当前页。SQLite 按范围和服务筛选，按 `LIMIT/OFFSET` 分页。明细搜索在停止输入 250 毫秒后应用，清空搜索或切回明细立即生效。搜索使用 Unicode 小写转换及字面子串匹配。模型和项目详情沿用分页查询，`get_usage_session` 按所选对话及其子线程读取时间线。`get_usage_overview` 按前端传入的本地小时或日期边界计算趋势、上期和活动图。

`save_usage_csv` 在系统保存窗口打开前读取相同筛选条件下的全部记录，逐行写入临时文件并结束读事务。用户确认位置后，在目标目录写入并原子替换文件。

Rust 每 5 秒检查本机用量扫描是否到期。主窗口未最小化且可见，或菜单栏 / 托盘面板可见时，间隔为 30 秒，否则为 5 分钟。间隔从上次扫描结束起算。窗口获得焦点或系统唤醒时立即检查，系统睡眠期间暂停。手动刷新不受自动扫描间隔限制。

窗口可见时，前端分别保留各视图最后一次查询，同一查询复用进行中的请求和结果。用量数据版本变化时清空查询缓存并重新查询。「用量」和「明细」在刷新或切换时间、服务、模型时保留上一次结果，等当前筛选的查询完成后原位更新。「用量」的汇总、排行、趋势、费用分项和活动图一起更新，时间轴和图例沿用对应查询的参数。滚动时间范围按分钟推进，新增记录随扫描更新。隐藏窗口时清空查询缓存、卸载图表并暂停前端计时和摘要请求，额度监测与通知由 Rust 独立调度。

## 官网与使用文档

`site/` 是独立的 Astro + Starlight 静态站点，使用 Node.js 22.23.4+ 和 pnpm 12.11.2+（12.x）。在仓库根目录安装桌面前端与官网的锁定依赖，再启动站点。

```sh
pnpm install --frozen-lockfile
pnpm --dir site install --frozen-lockfile
pnpm --dir site dev
```

运行 `pnpm --dir site build` 生成 `site/dist/`，运行 `pnpm --dir site preview` 查看构建结果。本地预览与[官网](https://sunpm.github.io/codex-quota/)共用 `/codex-quota/` 路径。

`main` 上的网站源码、引用的文档和图片或 Pages 工作流变更会触发 `.github/workflows/pages.yml`，构建并发布到 GitHub Pages。也可以从 Actions 手动运行 Pages 工作流。桌面应用沿用独立的构建和发布流程。

独立首页使用 `site/src/pages/index.astro`，文档沿用 Starlight。首页版本来自根目录 `package.json`，更新摘要与更新日志共用 `CHANGELOG.md`。首页和安装页共用 `Downloads.astro`，指向 GitHub 最新正式版的固定附件名，命名约定见[升级与发布](updating.md)。`/demo/` 以示例数据运行桌面前端，复用根目录 Vite 配置的插件和路径别名。

首页的 `ProductStory.astro` 在视口宽度达到 940px 时嵌入 `/demo/`，独立打开演示时才显示返回官网的入口。窄屏首次访问只展示 `docs/images/readme/` 中的额度、用量、对话和提醒特写。首页标题轮换独立于演示中的服务筛选，手动切换标题后停止轮换。

在线体验和截图共用 `src/lib/preview.ts`。Codex 用量示例按取整后的日用量分组、时段占比和平均 Token 构成生成，固定种子打乱顺序，日期相对浏览当天计算。项目、对话、账号额度和 Antigravity 记录均为虚构。

首页和 README 共用 `docs/images/showcase/` 下的中文深色截图。启动桌面前端的 `pnpm dev`，使用 `?preview` 离线示例、浏览器设备像素比 2、隐藏滚动条，以 1140 × 760 视口截取以下画面。

- `usage-dark.png` 选择「用量 → Codex → 30 天」，等待图表显示完整。
- `cycle-dark.png` 选择「用量 → Codex → 本轮 7 天」。
- `session-dark.png` 在「明细 → Codex → 按对话」打开今天的「优化额度卡片」。向下滚动到时间线和子代理合计，截取 `threads-dark.png`。
- `quota-dark.png` 选择「额度 → 全部」，保留两个服务的示例。
- `details-dark.png` 选择「明细 → Codex → 30 天 → 按记录」。点击一条已计价的 Fast 长上下文记录的时间，截取 `cost-dark.png`。

悬浮面板使用 `?preview&popover=1`，在 820 × 810 视口中只截取 `.popover-shell` 的 508 × 518 区域，保存为 `tray-dark.png`。README 封面和功能特写按 [cover.html](images/readme/cover.html) 中的尺寸和取景说明生成。更新后核对手机端特写是否完整。

`/usage/` 和专题文档从[快速开始](usage.md)及各专题目录的 README 加载。专题 URL 由 frontmatter 的 `slug` 指定。共用文档中的跨页链接指向专题目录，例如 `../quota/#菜单栏与系统托盘`。桌面端的「使用说明」指向快速开始的 `#antigravity-额度` 锚点。`/install/` 与 GitHub Release 共用[安装说明](release-notes.md)。`/changelog/` 直接渲染仓库[版本历史](../CHANGELOG.md)，用本地 Git 标签提供日期，版本号链接到对应发行页。

## Codex 低额度提醒（2026-11-13）

低额度判定位于 `quota-core::LowQuotaTracker`，只接收 Codex 成功读取后的已校验窗口。复用现有账号指纹、`SavedState` 原子保存及系统通知通道；先持久化观测和周期去重记录，再发送通知，保存失败不发送。观测基线与已消费周期分开保存，切换开关或修改阈值只重建基线；切换账号不比较不同账号的读数，同时保留仍未到期的各账号周期记录。

`quota.lowNotifications` 控制提醒（默认关闭）。`quota.lowThreshold.fiveHour` 和 `quota.lowThreshold.weekly` 分别对应 300 分钟与 10080 分钟窗口。其他窗口使用 `quota.lowThreshold`。新键缺失时继承该旧键，未配置时用 20%；三项均接受 1–99 的整数百分比。修改阈值只清除对应时长窗口的观测基线。阈值在偏好读取和保存命令各自的入口校验，内部按类型传递。触发规则见[提醒与公开动态](notifications/README.md)。

本次 `bash scripts/test.sh` 的 TypeScript 检查、Vite 构建和本机 Rust 编译通过，保留既有 chunk 大小提示。Chrome 完成一次离线设置关键流程：默认关闭、开启后阈值 `20`、保存 `25` 并切页保留、输入 `100` 被原生校验阻止，以及关闭监测时的禁用状态。Tab、方向键及 Enter 操作通过；默认、聚焦、失焦状态和相邻控件对齐均已观察。界面复用现有 Switch、Button、原生数字输入和主题，未引入设计系统变更。

### 实机补充验收（2026-11-13）

在 macOS 15.7.9 Intel 上，经用户授权，使用现有 `bash scripts/build.sh --bundles app` 构建当前通知实现并通过签名校验。临时应用标识和独立 `CODEX_QUOTA_DATA_DIR` 隔离验收设置，额度沿用官方 CLI 的真实登录态只读获取。未构造额度响应、修改观测记录、创建额外模型任务或替换已安装应用；以下时间均为 Asia/Shanghai。

| 范围 | 观察结果 |
| --- | --- |
| 真实越线 | 低额度提醒开启、阈值设为 12%；21:45:15 成功读取 7 天剩余 13%，21:48:05 成功读取 12%，重置时间均为 11/14 10:29。持久化的周期记录从 0 变为 1 |
| 系统通知投递 | 21:48:06 应用提交一次低额度通知，系统日志返回 `hasError: 0`，`usernoted` 确认 `shouldDeliver: true`，通知中心将其加入历史。两次人工测试通知与这一条自动低额度通知分别具有不同请求标识 |
| 跨重启去重 | 正常退出后，显式使用同一隔离目录重新启动；21:52:06、21:53:08 再次成功读取剩余 12%。开关、12% 阈值、同一账号窗口与重置周期的记录保留，系统日志没有新增通知请求。通知中心重新载入同一请求标识的历史条目不计作新通知 |

当前 Computer Use 环境被 macOS 识别为共享显示器，系统日志明确记录 `display shared`、`muted by display state`，因此横幅与声音被静音。上述结果验证真实服务越线、磁盘持久化、重启去重及系统投递；横幅外观、声音和点击通知返回未直接验收，不将系统静音策略当作应用故障。Windows、Apple Silicon 和其他系统版本未在本轮实机验收。

追加的设置父子层级只调整现有组件布局，通知判定和发送代码未变。`pnpm build` 的类型检查与前端构建通过；Chrome 一次关键流程通过两个服务的父子缩进、三级阈值及时间参数、输入与按钮对齐、默认／聚焦／失焦、Tab、两类时间编辑器的 Esc 返回，以及关闭 Codex 监测后的子项禁用与 Antigravity 独立可用。构建保留既有 chunk 大小提示。

收尾确认验收副本及其 Codex 查询子进程正常退出，原安装版保持运行。已清理临时应用、隔离数据、平台配置及专用缓存，原有 `dist` 应用包和产物清单已恢复。

## Antigravity 本地额度来源

`antigravity.quotaSource` 选择 `ide`、`desktop` 或 `cli`。首次开启默认 IDE，已开启的旧版 CLI 监测保留 CLI。手动和定时刷新共用同一入口。各来源分别保留内存快照，CLI 的服务端冷却独立于本地读取。

IDE 使用 SQLite 只读连接读取 `User/globalStorage/state.vscdb` 的 `antigravityUnifiedStateSync.userStatus` 行。优先检查 `Antigravity IDE` 目录，兼容旧版 `Antigravity`。Protobuf 只解码模型标签、额度比例及重置时间。SQLite 文件修改时间不代表额度变化；相同读数不推进变化时间。

独立 App 使用 macOS Accessibility 或 Windows UI Automation 定位已打开的 Models & Usage 面板，按分组标题和额度标签读取可见百分比。面板结构与 Google 桌面版 2.34.0 核对。采集不激活窗口或点击控件。没有可识别的额度时保留已有读数，不能将隐藏百分比或未知窗口补零。IDE 与独立 App 均不读取 OAuth 或本地服务令牌。

## Antigravity CLI 接入边界

CLI 来源使用官方 CLI 的 `agy -p /usage --output-format json`，不启动模型任务、不解析 TUI、不接入本地接口或自行获取 Google 凭据。执行前校验正式版版本：macOS 至少 1.1.11，Windows 至少 1.4.10；后者用于限定已核对的 headless 认证行为。通过 `CODEX_QUOTA_AGY`、`PATH`、用户安装目录查找原生可执行文件，Windows 只执行 `.exe`，不通过 shell、`.cmd` 或 WSL。

解析入口要求 `status=SUCCESS`、`command.name=usage`，读取 `command.data.groups` 的名称及 `buckets` 的 `id`、`name`、`window`、`remaining_fraction`、`reset_time` 和 `disabled`。分组不按模型写死；未知扩展字段可忽略，缺失或越界的比例保持未知，不能通过 clamp 伪造 0% / 100%。只有 `window=5h/weekly` 才标注具体窗口，不从名称、桶 ID 或重置日期推断。报告不提供可靠身份，因此个人额度不落盘、不参与历史和恢复提醒。

查询沿用 Rust / Tokio 子进程，每次使用私有临时工作目录，标准输入关闭，版本检查限 3 秒、额度读取限 90 秒，输出流分别限 1 MiB。所有应用启动的 `agy` 子进程收到 `AGY_CLI_DISABLE_AUTO_UPDATE=true`、`AGY_CLI_NONINTERACTIVE_HEADLESS=true`、`AGY_CLI_INTERACTIVE_HEADLESS=false`；不改写全局配置或登录存储。原始 stdout/stderr 不写日志或错误界面，stderr 只用于固定错误分类；不读取 CLI 日志文件。

macOS 使用独立进程会话，在本次临时目录中提供失败的 `open` / `xdg-open`，并设置 `BROWSER` 阻止自动浏览器登录。Windows 以 `DETACHED_PROCESS | CREATE_SUSPENDED` 创建进程，恢复执行前加入仅允许一个活动进程的 Job；不能成功建立限制时不执行查询。此限制同时禁止浏览器、MCP 与其他辅助子进程，配置了此类功能的 CLI 可能无法查询。结束、取消、休眠或退出时清理本应用拥有的进程和临时目录。

个人额度使用独立监测开关、调度、刷新状态和错误状态，共用设置中的刷新间隔。明确需要登录、安装或兼容性处理的 `requires_action` 错误停止自动重试，用户在终端处理后手动刷新；网络失败、未识别的 CLI 失败与超时按现有退避自动重试（30 秒起，最多 300 秒），限流继续遵守冷却时间。失败保留本次运行中的成功快照及时间。两项服务各自每十分钟轮询 AIHOT 公开动态，使用 ETag 检查更新。AIHOT 要求压缩传输，由 reqwest 协商 gzip 并自动解压响应。公开动态单独维护通知基线，不参与个人额度恢复判定。

后台拦截浏览器后仍以 CLI 的额度报告和错误输出判定查询结果。有效报告照常采用。CLI 在本次运行中已有成功读数时，首次收到登录提示按退避策略复查，连续两次收到登录提示才暂停自动刷新。成功或其他错误会中断连续计数。尚无成功读数时，首次收到登录提示就暂停自动刷新。暂停后提示用户先手动刷新，仍失败时再登录并手动刷新。空输出或原因不明的查询失败按退避策略重试。CLI 没有输出 `Retry-After` 时，已识别的限流按至少 300 秒冷却。macOS 清理范围为本应用创建的进程组，不能保证清理自行脱离该进程组的辅助进程。

参考源码、许可证及已知问题见[第三方来源](../THIRD_PARTY_NOTICES.md#antigravity-额度接入)。

### 前次离线验收（2026-11-08）

本轮按用户要求只做离线实现，未查询真实账号，本机未找到官方 `agy`。在 macOS 15.7.9 x86_64 上，`pnpm build` 的 TypeScript 检查与 Vite 构建，以及 `cargo check --locked --offline --manifest-path src-tauri/Cargo.toml` 均通过。未新增或修改自动化测试，也未使用临时脚本编写测试。

Chrome 专门代理完成一次离线关键流程验收：默认额度、未知额度、保留旧数据与成功时间的过期错误、刷新中和空态均显示正确；两项服务开关经 Space、Tab、失焦操作检查，关闭 Antigravity 只禁用自身公开动态通知，关闭 Codex 后共用刷新间隔仍可操作。验收发现 Antigravity 百分比缺少“剩余”标识，修复后已复核。该结果只证明离线界面行为，不证明服务连接、认证或系统集成。

| 环境 / 范围 | 本轮结果 |
| --- | --- |
| macOS 15.7.9 x86_64 | 前端与 Rust 编译检查通过，Chrome 离线关键流程通过 |
| macOS Apple Silicon、其他 macOS 版本 | 未编译、未验收 |
| Windows x64 | 未编译、未验收 |
| 两平台真实额度与官方界面对照、登录失效的静默行为、原生菜单栏 / 托盘 | 未验收 |

界面沿用现有 `surface`、原生选择器、Switch、Button 与主题，无新增设计系统，因此不改写 `DESIGN.md` 或 `.impeccable/design.json`。工具报告的 `DESIGN.md` 比 sidecar 更新属于既有文档差异，本轮保留。Chrome 截图 API 没有文档化的落盘方式，本轮未保存截图文件。

## 本地用量接入与验收（2026-11-09）

本轮将用量范围扩展为 Codex + Antigravity；额度采集继续沿用原有 CLI 路线。产品名、仓库名与正式 Bundle ID 保持不变。

### 读取、去重与费用

当时的 `quota-core::LocalUsageReader` 管理 `usage-history.json`、项目映射和扫描缓存。当前存储见[本地用量存储与查询](#本地用量存储与查询)。Antigravity 扫描器在每轮扫描时从两处发现数据根目录。

- 在 `GEMINI_CLI_HOME`（默认 `~/.gemini`）下读取 `antigravity-cli`、`antigravity` 和 `antigravity-acp`。
- 在 `T3CODE_HOME`（默认 `~/.t3`）下枚举 `{userdata,dev}/providers/antigravity/<实例>/antigravity-acp`，跳过符号链接实例和 ACP 根目录链接。

各数据根共用 `brain/<会话>/.system_generated/logs/transcript_full.jsonl` 与 `conversations/<会话>.db` 的解析和去重，兼容根目录中以会话 UUID 命名的 `.db`。

JSONL 仅导入已完成的 `PLANNER_RESPONSE`；同一 `step_index` 以文件内最后版本为准。原生 SQLite 只打开只读连接，在同一事务内读取 `steps`、`gen_metadata` 和项目元数据；有 WAL 时读取其已提交记录，不等待写锁。无 WAL 的已关闭数据库使用 `immutable=1`，避免创建 sidecar，读取前后核对主文件身份、大小、修改时间与 WAL 状态，变化时保留其他可读来源并报告覆盖缺口。这是本机普通只读打开已关闭 WAL 库失败后采用的上游已验证处理，不复制数据库或写入源表。

仅使用 `prost` 的小型字段声明，无构建期 Protobuf 生成器：

| 元数据 | 字段与口径 |
| --- | --- |
| 生成关联 | `steps.metadata.#20.#3` → `gen_metadata.idx`，索引零有效 |
| 模型 | JSONL 明确模型优先，其次原生 `gen_metadata.data.#1.#19`；最后采用已记录的 Model Selection 事件；无依据则 `unknown` |
| Token | 原生 `#1.#4` 的字段 2 / 3 / 5 为新增输入 / 总输出 / 缓存读取；有效 Protobuf 消息中省略的标量按其 schema 表示零。JSONL 缺失字段不会当零，可由对应原生计数补全 |
| 时间 | JSONL `created_at`，或直接关联的 `steps.metadata.#1`；独立生成只接受已确认的 `#1.#9.#4` 标准 Timestamp。没有可靠时间则不导入，不拿会话开始或文件修改时间代替 |
| 计时 | 原生 `#1.#11` 为首字耗时，`#1.#12` 为后续流耗时；显示仍带近似标识，不推断缺失计时 |
| 项目 | `trajectory_metadata_blob` 的 `workspace_uris #7`，兼容旧 `workspaces #1.#1`；仅唯一可确认的文件 URI 归属项目 |

Antigravity 输入不含缓存、输出已包含思考；这与 Codex 输入拆分的入口不同。内部继续使用归一化 `UsageTokens`，增加字段是否报告的标识，保留未知与真实零值的区别。只保留统计元数据，不保存消息正文、模型思考文本或登录凭据。

缓存以会话的 JSONL、SQLite 和 WAL 文件状态为依据；变化后重读该会话，以修正已完成步骤的重写。跨根目录按会话 UUID 与步骤去重，SQLite 独立生成按生成索引去重，建立关联后移除旧的独立生成键；纯会话索引从不占用日志候选。副本计数冲突采用最近修改来源并提示统计可能不完整，文件修改时间只用于来源选择。父会话中的代理消息、汇总和工具输出不额外累计 Token。

新记录使用 `antigravity:v2:` ID 前缀，沿用历史文件版本及 Swift epoch 存储兼容。旧版 Antigravity 记录保持原值，不自动加入统计；从可读源文件重新导入，因此不会把旧记录再加一次。清除历史按所选服务进行，包括该服务的旧记录，保留其他服务与模型定价；源文件不删除。重新扫描只失效所选服务缓存。

价格按 `service:model` 区分，复用 Rust Decimal。Antigravity 优先匹配完整名称，再匹配标准模型 ID 和[已确认的别名](data/README.md#token-与估算费用)。`trial`、`-n` 等未确认后缀保持未定价。Orchestrator 的规划别名只在 SQLite 逐次生成记录中解析，JSONL 模式名不能覆盖已识别的模型。原生来源未提供缓存写入时长，有写入计数时费用保持未知。公开价格更新失败保留原目录，自定义价格优先。历史记录按当前价格重新估算。

用量首页通过 `usage_cost_buckets` 一次读取筛选范围内的分项费用。前端传入服务、模型、起点和按时间递增的各时段结束时间。结束时间不计入当前时段，按本地日历生成边界，首尾时段裁到当前筛选范围。返回的 `buckets` 与趋势图逐项对应，`total` 是这些时段的分项合计。服务或模型为 `null` 时不限定该项。

对话详情调用 `usage_cost_totals`，一次传入当前线程和筛选范围内的已计价记录 ID。两处汇总都只纳入已计价的记录，复用 `usage_cost_detail` 所用的 `price_record_breakdown` 逐条计算，再用 Decimal 汇总新增输入、输出、缓存命中和缓存写入。长时缓存写入并入缓存写入。没有报告金额的分项省略，已知零金额保留。

### 上游与版本边界

先阅读 CC Switch #8693、#8914、#8941，再核对当前源码及 MIT 许可证：#8693 已合并，#8914 截至本次复核仍未合并；#8941 已关闭，源码中已有纯索引不遮蔽 transcript 的处理。对照 CodexBar 的本地 SQLite / 时间覆盖说明及 TokenUsageInsights 的原生项目元数据，固定源码与来源声明见 [第三方许可](../THIRD_PARTY_NOTICES.md#antigravity-本地用量)。

最低额度查询版本保持 macOS 正式版 1.1.11、Windows 原生正式版 1.4.10：前者由[官方变更说明](https://antigravity.google/docs/changelog)确认引入只读 print slash command；Windows 下限复核[已合并的 #290](https://github.com/hemsoft-dev/codexbar/pull/290)中的 headless 认证与 Job 条件。这个版本下限不代表所有历史格式都受支持。旧加密 `.pb`、未知 Protobuf 布局、缺少可靠时间或无法读取的数据明确报告未覆盖，不解密、不处理 Google 凭据、不增加本地服务导出路线。

### 本次结果与限制

| 环境 / 范围 | 结果 |
| --- | --- |
| macOS 27.2 Apple Silicon | 仓库 `scripts/test.sh` 的 TypeScript、Vite 构建与 Rust 检查通过；最终局部调整另跑类型检查与 Rust 检查，未重复前端构建 |
| 本机 Antigravity 2.29.0 原生记录 | 本次实际 Rust 桌面进程在隔离历史目录导入 324 条响应、11 会话、4 项目；全部补全原生模型与计时。多次后台扫描后仍为 324 条。新增输入 1,492,541、输出 362,001、缓存读取 17,656,799 |
| 旧历史与覆盖 | 本机 199 条旧 Antigravity 历史保留且未计入；79 份旧 `.pb` 未覆盖。Codex 原有历史保留。本机 CLI 目录没有完整日志，因此 CLI 来源发现已实现，尚无本机 CLI 历史样本实机验收 |
| 官方 CLI 真实额度 | `agy 1.5.3` 只读查询成功。Gemini 周额度 99.928343%、五小时 100%；Claude/GPT 两桶 100%；Argon 周额度 80.242974%，与官方界面的 100% / 80% 取整显示一致 |
| 官方界面关闭后查询 | 由 Computer Use 退出本轮启动的官方 Antigravity，并确认未运行；随后独立 CLI 查询仍成功。已使用周窗口的重置时间不变，分别为 2026-11-14 16:17:25 与 15:48:56（Asia/Shanghai），符合官方界面“5 天 5 小时”提示。条件为独立 CLI 已登录、系统登录存储可访问且网络正常 |
| 一次 Chrome 离线关键流程 | 服务筛选、概览 / 明细 / 侧栏一致、来源区分、未知模型 / 价格、按服务自定义价格、按服务清除与刷新通过；新增选择器默认、聚焦、失焦与相邻控件对齐通过。CUA 原生选项菜单中方向键没有可判断结果，键盘箭头未验收 |
| 原生额度、设置持久化与正常退出 | 按准确路径操作已安装的 0.25.5，临时开启 Antigravity 后成功读取关闭官方界面时的额度；分组及两个已用周窗口时间与 CLI 一致。99.928343% 按现有向下取整规则显示 99%，官方界面显示 100%。正常 `⌘Q` 后核对无应用或 `agy` 遗留，重开后监测开关保持开启，手动读取成功；验收结束已恢复原先关闭的 Antigravity 监测，其他原设置未变，原应用保持运行 |
| 原生菜单栏状态项与菜单 | 未验收；工具的应用窗口树无法观察系统状态栏。菜单栏显示偏好已核对，不能据此宣称状态项视觉与菜单交互通过 |
| 登录失效时静默失败与停止重试 | 未验收；当前 CLI 登录有效，未为构造失败而退出账号、读取凭据或修改官方配置。现有 `requires_action` 调度逻辑保留 |
| Windows、macOS Intel 及其他系统版本 | 本轮未编译、未验收。Windows 无终端闪现和单进程 Job 对实际配置的影响均未验收 |

原安装版重启时发现：内存额度快照已丢弃，但成功轮询的下一次期限仍在持久化调度中，导致启动后等待普通间隔才自动查询。已在本次代码的启动入口修复：已开启监测且无失败退避时重置普通下一次期限；服务端限流截止时间保持不变。修复后用独立数据目录运行真实桌面代码，沿用刚刚真实查询保存的下一次期限（10:56:27）；实际在 10:53:37 已成功取数，下一次期限推进到 10:58:37，失败计数为零，确认未等待旧的普通轮询期限（均为 Asia/Shanghai）。该实机检查使用现有生产读取器，没有新增测试代码。

真实服务查询经过用户授权；没有创建模型任务或保存登录凭据。本次新代码的本地历史验收使用临时应用标识与 `CODEX_QUOTA_DATA_DIR`；现有额度接入另在已安装 0.25.5 上验收，未替换 `/Applications` 的安装。没有新增或修改自动化测试，也没有临时断言或测试夹具。已有前端构建保留 chunk 大小提示；机械界面检查无新增发现。现有设计规则继续复用，未扩展设计系统，`.impeccable/design.json` 的既有不同步状态保留。

### 用量界面调整（2026-11-09）

服务筛选改为带品牌图标的原生单选分段，页头刷新按钮显示相对扫描时间；Tokens、费用和四项用量构成合并为横排指标。趋势图按服务堆叠，Tokens 与费用分开切换；模型、项目和对话共用汇总表区域。未定价记录不补零，全部未定价时显示明确空态。定价匹配规则保持不变，`-n`、`trial` 等未确认后缀仍需按完整模型名设置自定义价格。

本次 `pnpm build` 的类型检查与前端构建通过，保留既有 chunk 大小提示。Chrome 在当前窗口完成一次离线关键流程验收：图标默认、选中、聚焦、失焦与方向键操作，和相邻控件对齐；服务筛选、Tokens / 费用堆叠切换、全未定价空态、三种汇总维度、打开逐条明细以及刷新时间。发现并修复 SVG 内联地址导致 mask 无效、长表头不换行的问题后，仅复查受影响位置。工具不提供悬停与精确窗口尺寸调整，图表 tooltip 和 1140 / 860px 两个指定宽度未单独验收；未扩大浏览器或平台范围。

没有新增或修改自动化测试。机械检查提示的新字号已改用现有 18px；复用现有主题与组件，`.impeccable/design.json` 与 `DESIGN.md` 的既有不同步状态未扩展处理。图标和布局参考来源见随包 `usage-ui-NOTICE.txt` 与 `lobe-icons-LICENSE.txt`。

## 真实数据验收（2026-11-13）

本次在 macOS 15.7.9 x86_64 上，以 0.25.8 源码构建独立标识的原生应用，使用隔离设置与本机历史副本，日志和标题数据库只读连接到既有来源。额度监测、自动更新关闭；未替换已安装应用，未改动源日志、Codex 会话名称或登录态。费用对照内置的 2026-11-09 价格快照，以下时间均为 Asia/Shanghai。

### Codex 标题

- 真实标题索引与 SQLite 可读取，原生窗口未出现标题读取或扫描警告。
- 从标题索引副本暂移除一条已有改名记录，再原样追加回该记录，重放真实的旧标题 → 新标题。后台扫描先显示新标题，随后手动刷新仍正确；该会话保持 3 条记录、117,351 Tokens、精确费用 `$0.25927`。没有操作 Codex 的改名入口，此结果验证本应用对既有标题变更的读取与刷新。
- 无标题的真实历史会话在汇总与详情中回退到项目名，并保留会话 ID；3 条记录与费用不受影响。

### Codex 计数与费用

通过原生用量明细、逐条费用详情与会话汇总完成对照。普通样本来自既有历史，源 JSONL 已不在本机；Fast、长上下文与未定价样本另与仍保留的原始 JSONL 核对了计数和档位。未新增测试代码或断言，也未使用示例数据替代真实记录。

| 样本 | 真实计数与档位 | 原生分项 / 汇总结果 |
| --- | --- | --- |
| 普通：10-29 22:01:18，`gpt-6.1-terra` | 新增输入 10,629、输出 123、缓存命中 23,680；Standard ×1 | `$0.010629 + $0.000615 + $0.001184 = $0.012428`。同会话另两条为 `$0.0079658`、`$0.0024044`；3 条共 114,567 Tokens，精确汇总 `$0.0227982` |
| Fast：11-07 00:08:16，`gpt-6.1-terra` | 原始档位 `priority`；新增输入 11,863、输出 115、缓存命中 12,928；Fast ×2 | `$0.023726 + $0.00115 + $0.0012928 = $0.0261688`。会话全部 46 条均属此分档，共 3,200,254 Tokens，精确汇总 `$0.7055048` |
| 长上下文：11-06 23:56:45，`gpt-6.1-terra` | 新增输入 6,287、输出 44、缓存命中 270,720；总输入 277,007 超过 272,000，Standard ×1 | 输入 / 输出 / 缓存单价为每百万 `$2 / $7.5 / $0.1`；`$0.012574 + $0.00033 + $0.027072 = $0.039976`。会话 82 条普通分档 `$0.9980896` 加 9 条长上下文 `$0.3209321`，共 16,461,919 Tokens、`$1.3190217` |
| 未定价：11-07 00:17:27，`codex-auto-review` | 原始档位 `priority`；新增输入 17,741、输出 125、缓存命中 6,016 | 23,882 Tokens 保留；单价与倍率显示未知，分项、合计及会话汇总显示“未定价”，未补为零 |

分项与精确汇总一致；列表按现有规则格式化金额，核对使用详情及汇总提示中的精确值。本轮未发现需要修复的实现问题，仅补充验收记录。

### 覆盖与限制

| 范围 | 本轮结果 |
| --- | --- |
| macOS 15.7.9 Intel 原生窗口 | 上述真实数据关键流程通过；标题后台更新及手动刷新通过，隔离应用正常退出 |
| 构建 | `pnpm build` 的类型检查与前端构建通过；`bash scripts/build.sh --bundles app` 的 Rust release 编译、Tauri 打包与现有签名校验通过，保留既有前端 chunk 大小提示 |
| Antigravity 缺失计数、未知模型、缓存写入时长 | 未验收。本机无默认来源目录，历史中无 Antigravity 记录，用户确认没有其他本地目录；静态阅读实现不计作真实数据通过 |
| Windows、macOS Apple Silicon、其他 macOS 版本 | 本轮未编译、未验收 |
| Codex 实际改名入口、额度服务、菜单栏 / 托盘及通知 | 本轮未操作；标题更新采用已有改名记录重放，其他范围不属于本次数据对照 |

验收用索引副本、隔离历史、应用包与临时平台配置已清理，构建前已有的 `dist` 应用包和产物清单已恢复。未修改业务代码、价格目录或自动化测试。

## 通用工具方法

前端按需从 `@pmun/utils` 主入口导入，版本范围为 `~0.17.0`，当前锁文件解析为 0.17.0；该版本仅导出主入口，不使用 `/is`、`/date` 等子路径。2026-11-07 已核对[上游](https://github.com/sunpm/sunpm-utils)维护状态、issue、类型声明及发布包源码，8 类方法的适用范围如下。

| 类别 | 当前使用与取舍 |
| --- | --- |
| `is` | `isPlainObject` 用于本地明细偏好的读取入口；字段校验后向内传递视图与排序偏好。`isNumber` 不排除 Infinity，不能替换价格校验的 `Number.isFinite`。 |
| `date` | `formatDate`、`startOf`、`addDays` 实现本地日期键、日界线和自然日移动。统一传入 `Date`，避开库按数字位数推断秒 / 毫秒及将 0 视为无效时间的规则。保留现有 Intl 展示、受扫描时钟控制的筛选范围，以及区分未知时间和等待重置的倒计时。 |
| `array` | `groupBy` 用于程序生成的日期 / 小时键，`sortBy` 用于逐条明细的日期降序。该版本 `groupBy` 用普通对象存储分组，模型 / 项目等外部字符串键继续使用 `Map`。`unique`、`first`、`last`、`flatten` 等与现有原生写法相近，暂不替换；树、集合和随机方法暂无对应需求。 |
| `number` | `trimDecimalZeros` 清理精确金额字符串的尾零，不经过浮点数。`formatCurrency` 仍转换为 Number，不能用于精确费用聚合；保留 BigInt 聚合和当前小额显示精度。`clamp` 可用于未来的双向限值，现有简单范围表达式保留。 |
| `object` | `deepClone` 替换价格编辑草稿的 JSON 往返拷贝，适用于当前无环的普通对象。`pick`、`omit`、`mapValues`、合并工具暂无重复业务可替换；`mergeWithDefaultModel` 不代替入口字段校验。 |
| `string` | 大小写、模板、截断和数字串解析暂无需要；`parseJsonStr` 的回退值语义不同，保留 VueUse 管理的 JSON 读取。`escapeHtml` 不能代替更新说明的 DOMPurify 清理，`isValidUrl` 也不代替 HTTPS 来源限制。 |
| `url` | 当前只读取 `preview` 查询标记，原生 `URLSearchParams.has` 已足够；暂不接入查询对象、参数追加和斜杠处理方法。 |
| `promise` | `delay`、`timeout`、`retry`、`debounce`、`throttle`、`parallel`、`sequential` 暂无前端替换点。服务轮询及 Retry-After 冷却由 Rust 管理，通用重试不参与该流程。 |

库的主入口会初始化 Day.js 中文 locale 和日期插件，新增依赖的许可随现有 `scripts/collect-licenses.mjs` 生成并打包。

## 图标再生成

应用图标的源为 `scripts/make-icon.swift`。在 macOS 先生成 1024 像素 PNG，再由项目锁定的 Tauri CLI 转为平台图标。两项服务的托盘图标源为 `src-tauri/icons/tray-codex.svg` 与 `tray-antigravity.svg`（单色化自已登记的 LobeHub 品牌图标），同样通过官方 CLI 生成 PNG。只修改这些源文件，不手工编辑 PNG、ICNS 或 ICO。

```sh
swift scripts/make-icon.swift work/app-icon.iconset
pnpm tauri icon work/app-icon.iconset/icon_512x512@2x.png --output work/app-icons
cp work/app-icons/32x32.png work/app-icons/128x128.png work/app-icons/128x128@2x.png work/app-icons/icon.icns work/app-icons/icon.ico src-tauri/icons/
pnpm tauri icon src-tauri/icons/tray-codex.svg --png 32 --output work/tray-codex
cp work/tray-codex/32x32.png src-tauri/icons/tray-codex.png
pnpm tauri icon src-tauri/icons/tray-antigravity.svg --png 32 --output work/tray-antigravity
cp work/tray-antigravity/32x32.png src-tauri/icons/tray-antigravity.png
swift scripts/make-icon.swift work/dark-app-icon.iconset dark
cp work/dark-app-icon.iconset/icon_512x512@2x.png src-tauri/icons/dock-dark.png
```

生成后清理 `work/app-icon.iconset`、`work/app-icons`、`work/tray-codex`、`work/tray-antigravity` 和 `work/dark-app-icon.iconset`。托盘使用独立的单色图形，不从带背景的应用图标裁切。

macOS 共用一个 Tauri 状态项。`platform.rs` 按监测状态及 `menuBar.codex.visible`、`antigravity.cli.showTray` 组合服务分组、辅助功能描述与倒计时。Codex 优先匹配主额度组的 300 和 10080 分钟窗口。Antigravity 按 `5h`、`weekly` 分别取最低有效读数，未标明窗口的记录只在没有已启用的已知窗口时参与汇总。`platform/macos_tray.rs` 在 AppKit 状态栏按钮上设置单行标题或双行模板图，按屏幕倍率绘制。面板内主动选择的服务保存在 `menuBar.popoverService`，单行入口不会覆盖它。

Windows 为两项服务各保留一个托盘图标和悬停提示。运行时读取 `SystemUsesLightTheme` 判断任务栏颜色，深色（或读取失败）时把同一单色图标转为白色，在窗口主题事件与每次托盘更新时复查。

发布流程与签名配置统一见 [打包、更新与发布](updating.md)。第三方来源与许可见 [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md)。

### 官方定价维护

`crates/quota-core/src/official_pricing.rs` 解析 OpenAI 和 Google 的官方 Markdown，在线更新与内置快照生成共用同一实现。OpenAI 按同级标题区分 Standard、Fast 和 Ultrafast 的文字 Token 表，单独读取 Codex 专用模型的标准价与 Fast 价，只有全部 Token 单价和长上下文档位比例一致时生成速度倍率；未提供长上下文 Fast 价或无法统一倍率的条目保持未知。Google 仅读取已确认文字模型的 Standard 付费列，区分 200K 上下文分档和带生效日期的促销价，不读免费、Batch、存储与工具价格。Antigravity 不推断实际订阅计费档位或缓存时长。

桌面端的“自动检查更新”同时控制官方定价的每日刷新。手动刷新和后台刷新共用下载、校验与重算流程。`priceRefreshes` 按来源保存快照日期、下次请求时间与限流冷却期限。成功的价格合并后只重算一次历史，失败的来源保留上次单价和日期，至少一小时后自动重试。自定义单价始终优先。

运行 `node scripts/update-prices.mjs` 下载公开文档并通过 `src-tauri/examples/update-prices.rs` 生成 `official-pricing.json`，同步 `BUNDLED_PRICE_DATE` 后审查 diff；不要手工修改生成 JSON。旧 `pricing-catalog.json` 只为当前官方页面未列出的历史模型提供兼容价格。旧设置的 models.dev 下载目录不覆盖新官方快照，自定义价格仍优先；`official_pricing` 标记新下载目录。内置快照核验于 2026-12-14，含 OpenAI 的 50 条服务与模型组合和 Google 的 12 条模型价格。

官方页面没有本项目可直接使用的统一价格 JSON API，解析结构变化时更新会报错并保留该来源的价格。2026-11-09 查阅 AIHOT 公开 OpenAPI，未找到模型价格查询端点；其价格榜单未作为机器更新来源。价格日期是快照核验/更新日期，不是历史账单日期；Google 促销到期后需更新，不在本地猜测未公布的未来价格。

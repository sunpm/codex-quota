# 打包、更新与发布

跨平台版本使用 Tauri 2 updater。默认开启“自动检查更新”，启动应用或重新打开主窗口时检查最新正式版。已有新版可用或更新失败待重试时，重新打开主窗口会保留当前结果。应用持续运行时，距上次检查满 24 小时会再次检查。检查失败或取消时，仍可从原入口查看新版或重试安装。确认安装后，应用下载并验证更新，安装完成后重启。更新保留原有设置与用量历史。

自动检查发现新版后，侧栏「今日」上方会显示「更新至 v…」。点击查看当前版本、目标版本、可用的发布日期和更新摘要。「完整更新日志」打开该版本的 GitHub 发布页。也可以在「设置 → 通用 → 软件更新」或菜单栏、托盘的右键菜单中检查更新。

选择「稍后」可关闭窗口，之后仍可从侧栏查看新版。点击「下载、安装并重启」后，侧栏和更新窗口都会显示下载进度。更新窗口还会显示已下载大小和更新包总大小（如可用）。关闭窗口后下载继续，需要停止时点击「取消下载」。更新失败可在窗口中重试或选择「手动下载」前往发布页。

本文是当前打包入口、产物和发布流程的维护文档。应用版本以 `package.json` 为准；Release 固定安装提示维护在 [release-notes.md](release-notes.md)，版本变更统一保存在 [CHANGELOG.md](../CHANGELOG.md)。手动发布时由 GitHub 原生 Release Notes 生成变更，CI 直接使用已提交的版本段落。

## 手动发布

普通 PR 合并只触发 `Check` 编译检查，可以持续累计改动。准备发版时，由维护者在本机显式运行：

```sh
pnpm release 0.25.3
```

支持 `X.Y.Z`、`X.Y.Z-beta.N` 和 `X.Y.Z-rc.N`；用 `pnpm release --help` 查看用法。需要已安装锁定依赖、Node.js、pnpm、Rust、Git 和已登录的 GitHub CLI（`gh`），并具备仓库推送权限。命令要求当前为 `main`、工作区干净（包括未跟踪文件），拉取远端引用后本地提交与 `origin/main` 一致，目标版本高于源码版本及最近正式版，且标签未被使用。脚本不自动合并分支。

`scripts/release.mjs` 按顺序执行：

1. 从最近成功发布的正式版到当前远端提交，通过 GitHub 原生 API 生成一次变更说明。按 PR 标题生成用户摘要，原始记录折叠在「完整变更记录」中，一起插入 CHANGELOG 顶部。旧版本保持原样，预发布同样从最近正式版累计。
2. 更新 `package.json` 和 `src-tauri/Cargo.toml`，通过 `cargo tree --offline` 更新 `Cargo.lock`。Tauri 配置引用 `../package.json`，网页预览直接导入该版本，不另存版本号。
3. 运行 `pnpm build`、`cargo check --locked` 和 `git diff --check`，展示版本、锁文件与日志差异。
4. 在终端确认后，提交这四个文件、创建对应标签，并用一次 `git push --atomic` 推送 `main` 与该标签。标签推送触发下面的 CI 发布；脚本随后结束，不等待构建。

摘要中的「新增」取自 `feat`，「修复」取自 `fix`，其余产品变化归入「改进」。`build`、`chore`、`ci`、`docs` 和 `test` 仅保留在完整记录中。摘要使用标题去掉类型、作用域、作者和 PR 链接后的文字。拟定 PR 标题时，用用户能看到的变化描述结果。

确认前不会提交、创建标签或推送。取消或检查失败时，保留本地改动供审阅，不自动回滚；再次运行需先将本次准备的改动处理干净。推送失败时保留本地提交和标签，排除原因后可重试同一条 `git push --atomic origin main refs/tags/<版本标签>`；不重复创建标签，也不强制覆盖远端。若仓库要求所有变更经 PR 合并，可将准备好的四个文件走 PR，再在合并提交上手动打同版本标签。

首次接入已将源码版本对齐现有 `v0.25.2` 标签，并按 GitHub 原生生成结果补齐 `0.25.1`、`0.25.2` 日志；没有重写既有标签。旧版本的人工整理条目保留。

流程参考 [Vue 3 手动发布脚本](https://github.com/vuejs/core/blob/main/scripts/release.js)，使用 Node.js 标准库和仓库现有工具自行实现，未复制外部代码或增加依赖。版本来源依据 [Tauri version 配置](https://v2.tauri.app/reference/config/#version)，并核对了上游关于多处版本同步的 [issue #15264](https://github.com/tauri-apps/tauri/issues/15264)。

## 本地打包

需要 Node.js 22.12+、满足 `package.json` 中 `engines.pnpm` 范围的 pnpm、Rust stable（至少 1.90），以及 [Tauri 平台依赖](https://v2.tauri.app/start/prerequisites/)。macOS 安装 Xcode Command Line Tools；Windows 安装 Visual Studio C++ Build Tools 与 Windows SDK。CI 从该字段读取 pnpm 版本范围，依赖仍通过锁文件和 `--frozen-lockfile` 固定。

在仓库根目录安装锁定依赖后，构建当前平台：

```sh
pnpm install --frozen-lockfile
node scripts/build.mjs
```

`scripts/build.mjs` 是 macOS、Windows 的共同实现，可在 PowerShell 或终端执行。`bash scripts/build.sh` 是同一实现的兼容入口；`scripts/package-dmg.sh arm64|x86_64` 只负责转换 Mac 架构参数。

| 构建目标 | 执行环境 | 命令 | 安装包（位于 `dist/`） |
| --- | --- | --- | --- |
| macOS Apple Silicon | macOS | `node scripts/build.mjs --target aarch64-apple-darwin` | `CodexQuota-macOS-AppleSilicon.dmg` |
| macOS Intel | macOS | `node scripts/build.mjs --target x86_64-apple-darwin` | `CodexQuota-macOS-Intel.dmg` |
| Windows x64 | Windows | `node scripts/build.mjs --target x86_64-pc-windows-msvc` | `CodexQuota-Windows-x64-setup.exe` |

Mac 双架构构建前用 `rustup target add aarch64-apple-darwin x86_64-apple-darwin` 安装两个目标，再依次执行上表的 Mac 命令。Windows 使用原生 Windows 环境或下述 GitHub Actions runner，不在 Mac 上另建交叉编译流程。

默认 Mac 生成 `.app` 和 DMG，Windows 生成 NSIS 安装器。只检查 Mac 应用包时可加 `--bundles app`。Mac 应用副本在 `dist/macOS-AppleSilicon/Codex Quota.app` 或 `dist/macOS-Intel/Codex Quota.app`；打包不替换 `/Applications` 中的安装。构建前退出正在使用的对应 `dist/` 副本。

构建顺序为：生成依赖许可 → Tauri `beforeBuildCommand` 执行一次 `pnpm build` → Cargo 使用 `--locked` 编译 → Tauri 打包 → 核验并复制产物。前端和 Rust 编译失败都会终止打包，不需要先手动再构建一次前端。依赖许可由 `collect-licenses.mjs` 从已安装 pnpm 依赖和 Cargo metadata 生成，写入随包的 `Resources/ThirdPartyNotices/dependencies-LICENSES.txt`；不要手工修改。

普通本地构建无需更新签名密钥，不生成 `.sig` 或签名更新归档。构建始终使用 `package.json` 的版本号，并校验 Cargo 版本一致。`RELEASE_TAG` 非空时必须等于 `v` 加源码版本，同时提供更新签名密钥及 `RELEASE_NOTES_FILE` 指向的本版本 Markdown 变更说明；不再以标签静默覆盖源码版本。`release-assets-<平台>.json` 是构建脚本输出给汇总步骤的内部清单，不是用户安装包。

本地可选设置 `RELEASE_NOTES_FILE`（相对于构建命令的工作目录或绝对路径），兼容原 `CODEX_QUOTA_RELEASE_NOTES_FILE`。两者同时非空时优先使用前者，构建脚本转换为 Rust 构建入口沿用的原变量，将 UTF-8 Markdown 嵌入安装包。此文件应为对应版本的实际变更，不使用 `docs/release-notes.md` 中的通用安装提示代替。

应用展示 `<!-- app-summary -->` 与折叠记录之间的分类摘要。没有摘要标记时，按原有 Markdown 显示标题、列表、代码、链接和 `details` / `summary`。渲染后统一清理 HTML，保留排版标签与必要属性，不加载图片或执行脚本，链接沿用应用的外部来源限制。

打开新版说明时，应用将目标版本记在 `updates.previewedReleaseNotesVersion`。后台检查不会标记已读。安装后首次启动时，已预览该版本或未提供说明就不弹窗。其余情况在关闭说明后用 `updates.lastShownReleaseNotesVersion` 记录当前版本。

## CI 打包与发布

本项目的 `Release` workflow 固定完整提交 SHA 调用 [tauri-release-workflows](https://github.com/sunpm/tauri-release-workflows) 的 `tauri-release.yml`。共享仓库维护平台编排、CHANGELOG 提取、完整更新清单与 Release 发布；本项目保留版本准备命令、构建脚本、产品配置、安装提示和签名密钥，Releases 与更新地址仍属于本项目。

三个目标并行运行 `node scripts/build.mjs --target <目标>`。Apple Silicon 和 Intel 分别使用 `macos-15` 和 `macos-15-intel` 原生构建。Windows x64 使用 `windows-latest`。共享流程通过 `RELEASE_NOTES_FILE` 传入同一份变更说明，仅构建步骤获得调用方显式传入的签名私钥。

各目标通过 [rust-cache](https://github.com/Swatinem/rust-cache) 分别缓存 Rust 发行依赖。[GitHub 不同标签不能互读缓存](https://docs.github.com/en/actions/reference/workflows-and-actions/dependency-caching#restrictions-for-accessing-a-cache)，因此 `main` 的 `Check` 在缓存缺失时用 `tauri build --no-bundle` 完成前端和桌面编译，成功后保存依赖。缓存命中时及 PR 检查中沿用前端构建与 `cargo check`。在 `main` 手动打包也可生成缓存。

标签发布直接读取已有缓存，未命中时正常编译，不等待并行的 `Check`。升级共享流程时，保持两边的 Rust 工具链、缓存 action 版本、`src-tauri` 路径和 `release-<目标>` 共享键一致。

共享流程升级时审阅变更，再更新 `.github/workflows/release.yml` 的完整 SHA；其内部 action 通过 `$/` 引用同一提交，不跟随共享仓库的 `main`。通用发布逻辑在共享仓库修改，不在本项目恢复重复脚本；其他项目接入参数和产物清单约定见共享仓库 README。

| 入口 | 结果 |
| --- | --- |
| PR 检查 / 推送到 `main` | 运行 `Check` 编译检查，不发版 |
| Actions → Release → Run workflow | 打包所选分支或标签，安装包保存在 `release-<target>` artifacts 中，保留 7 天；不生成更新签名，不创建或发布 Release |
| `pnpm release <版本>` 确认后推送版本标签 | 校验版本与 CHANGELOG，使用更新签名密钥生成三平台安装包和更新包，全部成功后汇总并发布 |

手动入口需要工作流文件已进入仓库默认分支，待构建代码也需先提交、推送到所选分支。已有运行记录的工作流也可通过 `gh workflow run release.yml --ref <分支>` 指定分支，详见 [GitHub 手动运行说明](https://docs.github.com/en/actions/how-tos/manage-workflow-runs/manually-run-a-workflow)。它使用源码中的版本号，适合验证 macOS / Windows 安装包；下载 workflow artifact 后解压即可取得对应安装器。

标签发布依次执行：

1. 共享流程的 `prepare` action 校验标签等于源码版本，从 CHANGELOG 提取该版本段落并保存为 artifact；缺少对应段落或内容为空时停止。不在 CI 重新生成说明。
2. 三平台安装锁定依赖，下载同一份说明，注入公钥及说明路径，校验标签与源码版本一致后运行统一构建入口；安装产物上传为 workflow artifact。
3. 共享流程的 `publish` action 根据预期平台和本项目输出的 `release-assets-<平台>.json` 检查三套产物、版本与签名附件，生成 `latest.json` 和 `SHA256SUMS.txt`；读取 `docs/release-notes.md` 并附上本次变更，生成 `dist/release-notes.md`。应用内更新清单只包含本次变更，不重复安装提示。
4. 安装包、签名、完整清单和校验值上传 draft Release，全部成功后才公开。预发布不替换 latest。
5. 正式版发布成功后，`homebrew` 任务调用 [Homebrew Tap](https://github.com/sunpm/homebrew-tap) 的共享工作流，从该版本的 Apple 芯片和 Intel DMG 更新 `codex-quota` 的版本号和 SHA256。手动打包和预发布不更新 Tap。

仓库 Actions Secret `HOMEBREW_TAP_KEY` 存放 Tap 专用可写部署密钥的私钥。若只有 `homebrew` 任务失败，修复后在 Actions 中重跑失败的任务即可，无需重新发布。

三平台构建从同一 artifact 嵌入版本说明，汇总步骤将同一内容写入 `latest.json`，并与通用安装提示组合为 Release 正文，避免安装后与更新前看到不同说明。

提交、推送和版本标签仍需用户授权。修改或运行只打包工作流不代表已发布；编译和产物检查不能代替安装与真实升级验收。

## 从旧应用标识升级

使用 Tauri 的旧版可以直接在应用内更新到 `local.codexquota.app`。手动覆盖安装前请先退出旧版。设置、窗口位置、模型价格和用量历史继续从原 `CodexQuotaDock` 数据目录读取。首次打开新版时，会从旧标识 `local.codexquotadock.app` 导入 WebView 保存的筛选、列宽和分页偏好。

macOS 会按新标识管理通知和登录项。原先开启了登录启动时，应用会向系统重新注册；如系统要求批准，请在系统设置中允许。Windows 安装器沿用旧发布者和产品名，以便找到原安装目录。

## 从 Swift / Sparkle 版本迁移

旧版使用 Sparkle XML appcast，新版使用 Tauri 的 JSON 清单与 minisign 更新签名。**需要退出旧版并手动安装一次 Tauri 版本。** 不把 Tauri `.app.tar.gz` 或 Windows 安装器写进旧 Sparkle 清单，也不假定两套密钥可互换。

首次启动时，如果尚无 Tauri 设置文件，应用从 macOS 旧偏好域 `local.codexquotadock.app` 导入设置、定价、额度趋势与通知基线。已采集用量继续使用原历史文件。

历史 Release 中的 Sparkle 包和 appcast 保留；新 Release 不生成 Sparkle appcast。旧客户端因最新 Release 不含旧清单而无法自动更新时，应从发布页手动安装。后续 Tauri 版本通过 `latest.json` 更新。旧版源码、签名配置与 2026-10-29 的实际验收记录见 [Swift / Sparkle 归档](archive/updating-sparkle.md)，不适用于新更新器；当前仓库已移除旧构建与 appcast 工具。

## 更新清单与安装包

正式更新源为 `https://github.com/sunpm/codex-quota/releases/latest/download/latest.json`。清单包含版本、说明、时间，以及三个平台的固定标签下载地址和签名：

| 平台键 | 更新包 | 首次安装 |
| --- | --- | --- |
| `darwin-aarch64` | `CodexQuota-macOS-AppleSilicon.app.tar.gz` | Apple Silicon DMG |
| `darwin-x86_64` | `CodexQuota-macOS-Intel.app.tar.gz` | Intel DMG |
| `windows-x86_64` | `CodexQuota-Windows-x64-setup.exe` | 同一 NSIS 安装器 |

最新正式版仍为旧 Sparkle 发布、尚无 `latest.json` 时，应用回退查询 GitHub 正式版信息：没有更高版本则显示“已是最新版本”；存在更高版本则显示版本与说明，通过发布页手动安装。此路径不启用应用内安装。网络或清单解析失败仍显示错误，不视为已是最新版本。

使用 Tauri v2 的 `createUpdaterArtifacts: true`，由官方 CLI 生成更新包和 `.sig`。macOS 更新包是应用归档，DMG 用于首次安装；Windows 使用 NSIS 安装器。更新器下载后使用应用内公钥验证签名，验签失败不得安装。

预发布同样生成签名包，但发布为 prerelease 且 `latest=false`，默认正式更新源不会指向预发布。版本按 SemVer 比较，发布标签为 `vX.Y.Z`、`vX.Y.Z-beta.N` 或 `vX.Y.Z-rc.N`。

## 签名配置

现有 Sparkle secret 不用于 Tauri。已于 2026-11-06 经维护者授权创建项目独立的 Tauri 签名密钥，并配置下述 GitHub variable 和 secret；旧 Sparkle 配置保留。本机备份位于仓库外的受限目录，后续发布复用同一密钥，不重新生成或替换。

私钥需要另存一份到加密存储；GitHub secret 不能替代维护者自己的备份。重新创建或轮换密钥仍需单独获得凭据操作授权。

官方 CLI 命令为 `pnpm exec tauri signer generate --write-keys <仓库外路径>`。只在可信环境交互执行，不把私钥或密码写入命令参数、日志、聊天和仓库。详细格式见 [Tauri 更新器文档](https://v2.tauri.app/plugin/updater/)。

GitHub Actions 配置：

| 类型 | 名称 | 内容 |
| --- | --- | --- |
| Repository variable | `TAURI_UPDATER_PUBLIC_KEY` | Tauri 生成的完整公钥内容 |
| Repository secret | `TAURI_SIGNING_PRIVATE_KEY` | 私钥内容 |
| Repository secret | `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | 私钥密码；无密码时为空 |

`scripts/build.mjs` 把公钥和更新产物开关写入临时 Tauri 配置，构建后清理；版本由基础 Tauri 配置读取 `package.json`，私钥仅由官方 CLI 从环境读取，不写入该配置。带 `RELEASE_TAG` 的发行构建缺少公钥或私钥时直接失败。普通本地构建无需密钥，不生成签名更新包；未配置公钥时应用提供发布页入口。

更新签名与 Apple Developer ID 签名 / 公证、Windows Authenticode 签名不同。macOS 默认由 Tauri 对完整应用包执行 ad-hoc 签名，构建入口通过 `codesign --verify --deep --strict` 核验后才复制到 `dist/`。当前流水线未配置平台证书，不声称通过平台公证。不要复用或替换旧 Sparkle 密钥来绕过新配置。

## 验证

macOS 或 Windows Git Bash 使用 `bash scripts/test.sh`，它依次运行额度恢复回归测试、前端类型检查与构建、Rust 编译检查。Windows PowerShell 可执行以下命令。

```powershell
cargo test --locked --manifest-path src-tauri/Cargo.toml -p quota-core --test quota_recovery
pnpm build
cargo check --locked --manifest-path src-tauri/Cargo.toml
```

`Check` 仅在 PR 和推送到 `main` 时编译三平台，不生成安装器。需要验证安装包时使用 `Release` workflow 的手动入口。编译检查不替代运行时行为与升级验收。

### 升级验收边界

首次接入新更新器需要在隔离的临时安装中，用版本递增且公钥相同的两个包完成一次真实升级，覆盖用户确认、下载、验签、安装、重启和设置 / 历史延续。macOS 与 Windows 分别验收，不替换用户正在使用的 `/Applications` 安装或 Windows 安装目录。

使用单独的数据目录和关闭监测的验收配置，避免访问真实登录态；不要以旧 Swift 检查或旧 Sparkle 升级记录代替 Tauri 验收。当前文档记录流程，未宣称已在 Windows 实机或真实签名发布源完成新更新器升级验收。

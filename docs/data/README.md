---
title: 数据与定价
slug: usage/data
description: 了解 Codex 与 Antigravity 的日志范围、历史保存位置、Token 计算和模型价格。
---

## Codex 本地历史

应用读取 `~/.codex/sessions/` 和 `~/.codex/archived_sessions/` 下的 `.jsonl` 与 `.jsonl.zst`。Windows 的 `~` 表示当前用户目录。使用其他数据根目录时，可设置 `CODEX_HOME`。

- 每条记录按日志报告的逐次用量统计，缺少逐次用量的旧事件不从累计值倒推。普通与压缩副本、归档和分段只计一次。旧格式分支中与父会话相符的连续重放记录只计入父会话。
- 远程上下文压缩将本次用量明确记为零时，按配对响应的真实用量计一次。模型优先取该条记录中的名称，缺少时沿用会话当前模型。
- `codex-auto-review` 有独立的用量记录。它的 Tokens 也会计入本机统计，没有对应的 API 单价时显示「未定价」。[Codex 的套餐用量说明](https://help.openai.com/en/articles/11369540-using-codex-with-your-chatgpt-plan)
- 会话标题取自 `session_index.jsonl` 与 `state_5.sqlite` 元数据，优先使用状态数据库中的有效标题。数据库可通过 `config.toml` 中的 `sqlite_home` 或 `CODEX_SQLITE_HOME` 指定，配置文件优先。无标题时展示项目名及短会话 ID。

## Antigravity 本地历史

| 来源 | 默认根目录 |
| --- | --- |
| Antigravity CLI | `~/.gemini/antigravity-cli/` |
| 桌面端 | `~/.gemini/antigravity/` |
| 独立 ACP | `~/.gemini/antigravity-acp/` |
| T3 Code | `~/.t3/{userdata,dev}/providers/antigravity/<实例>/antigravity-acp/` |

可用 `GEMINI_CLI_HOME` 指定替代 `.gemini` 的绝对路径，用 `T3CODE_HOME` 指定替代 `.t3` 的根目录。在「用量」页悬停「本机日志」文字可查看实际读取位置。

- **JSONL** 读取 `brain/<会话>/.system_generated/logs/transcript_full.jsonl` 中已完成且带真实 Token 计数的生成步骤。
- **SQLite** 读取 `conversations/<会话>.db`，也支持桌面根目录的 `<会话>.db`。有唯一可确认的工作目录时，可按项目归类。
- 同一会话的副本按步骤或生成索引去重，步骤重写后会修正已保存的记录。子代理只计自身生成的记录。时间取自响应或原生步骤，缺少可靠时间的记录会跳过。扫描范围为上述 JSONL 与 SQLite，旧加密 `.pb` 不在扫描范围内。

只要本机保留了可读取的记录，首次安装也能导入。旧版 Antigravity 采集记录继续保留，当前统计采用从原生 JSONL 与 SQLite 重新导入的数据。

## Token 与估算费用

总 Tokens 为新增输入、输出、缓存命中与缓存写入之和。缓存命中率为缓存命中除以全部输入（含缓存），分母为零时显示「—」。记录数是能从日志确认的用量事件数。

Codex 输入扣除已命中的缓存，推理 Token 已包含在输出中。Antigravity 原生输入已排除缓存读取，输出已包含思考 Token。缺少某个分项时只展示已知计数，未报告与实际为零分开显示。

费用按每百万 Tokens 的美元 API 单价计算，只能用于比较本地用量。订阅账单、账户额度扣减和工具附加费各有独立口径。汇总只加总能完整计价的记录。部分记录缺价时可查看已计价条数与总条数，完全缺价则显示「未定价」。

### 计费档位与长上下文

单条请求的全部输入（含缓存）超过长上下文阈值时才使用长上下文单价。Codex 明确给出的 30 分钟和 12 小时缓存写入量分别计价。Fast、Ultrafast 使用能确认的档位倍率。旧记录未提供档位时标为「Standard（估算）」，明确报告了未知档位则保持未定价。

Antigravity 使用公开文字 Token 的基准单价。模型或主要计数未知、存在缓存写入却无法确认时长时，该条记录保持未定价。

### 查看或修改模型价格

1. 打开「设置 → 模型定价 → 管理定价…」，选择服务。可筛选「有用量」「含未定价」或「自定义」。
2. 选择模型，编辑对应单价。空白表示未知，`0` 表示免费。可以配置速度倍率和长上下文价格，清空阈值可取消长上下文分档。
3. 保存后，已保存的历史记录也按当前价格重新估算。移除自定义价格后恢复公开价格。日志缺少模型名称时，无法通过补填价格使之计价。

「更新官方价格」从三家官方价格页刷新价格快照。自定义价格优先。开启「设置 → 软件更新 → 自动检查更新」后，每 24 小时自动刷新一次。失败时沿用上次快照。Google 使用付费 Standard 文字 Token 单价。免费层、Batch、缓存存储和工具费用不计入此估算。[OpenAI 定价](https://developers.openai.com/api/docs/pricing) · [Google 定价](https://ai.google.dev/gemini-api/docs/pricing) · [Anthropic 定价](https://platform.claude.com/docs/en/about-claude/pricing)

## 管理已保存历史

统计包含本机现存日志及已采集历史，可能涉及多个账号。应用只保存统计所需元数据，不保存消息正文。macOS 数据位于 `~/Library/Application Support/CodexQuotaDock/`，Windows 位于 `%APPDATA%\CodexQuotaDock\`。

`usage-history.json` 保存已采集的用量。Codex 额度趋势与通知记录也保存在此目录，Antigravity 的个人额度读数只在本次运行期间保留。

在「设置 → 用量历史」展开「最近扫描结果（Codex 与 Antigravity）」，即可查看两项服务整次扫描的诊断。展开不会重新扫描。时间和文件数都属于上次完成的扫描，文件数包含复用缓存的用量文件。首次扫描未完成时只显示诊断。

部分日志无法读取时，仍可查看已计入的用量。标题索引无法读取只影响对话名称。历史写入失败时，新增用量暂存在内存中，下次扫描会重试保存。扫描完成后会更新诊断。「未找到支持的用量记录」表示没有可统计的记录，无法据此判断磁盘上是否有旧格式文件。

选择服务后可以执行以下操作。

- **重新扫描**重新读取该服务的现存日志，保留已保存历史，适用于文件被移动、补回或重写后核对读数。
- **清除已保存历史…**在确认后删除该服务已保存的记录，再从现存源文件重新采集。仅留在应用历史中的记录会随之删除。Antigravity 也会清除旧版记录。源日志、另一项服务的记录和模型价格保持原样。

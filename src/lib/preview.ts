import type { Message } from './i18n'
import { defaultDetailColumns } from './detail-columns'
import type { AppSnapshot, CostBreakdown, SessionCosts, TraySummary, UsageRecord, UsageService, UsageTokens } from '@/types'
import { startOfDay, summarize } from './usage'
import officialPrices from '../../crates/quota-core/src/official-pricing.json'
import { version } from '../../package.json'
const usageExamples: { model: string; tokens: UsageTokens; tier: string; detail: CostBreakdown }[] = [
  {
    model: 'gpt-6.1-sol', tier: 'standard',
    tokens: { input: 2100, output: 1200, cached: 8400, cacheWrite: 0, cacheWriteLong: 0, cacheWriteReported: false },
    detail: { unpricedReason: null, pricingModel: 'gpt-6.1-sol', longContext: false, contextThreshold: null, multiplier: '1', total: '0.02535', components: [
      { kind: 'input', tokens: 2100, rate: '2.5', amount: '0.00525' },
      { kind: 'output', tokens: 1200, rate: '15', amount: '0.018' },
      { kind: 'cached', tokens: 8400, rate: '0.25', amount: '0.0021' },
      { kind: 'cacheWrite', tokens: 0, rate: null, amount: '0' },
      { kind: 'cacheWriteLong', tokens: 0, rate: null, amount: '0' },
    ] },
  },
  {
    model: 'gpt-6.1-terra', tier: 'fast',
    tokens: { input: 200000, output: 1200, cached: 10000, cacheWrite: 0, cacheWriteLong: 0, cacheWriteReported: false },
    detail: { unpricedReason: null, pricingModel: 'gpt-6.1-terra', longContext: true, contextThreshold: 200000, multiplier: '2', total: '2.082', components: [
      { kind: 'input', tokens: 200000, rate: '5', amount: '2' },
      { kind: 'output', tokens: 1200, rate: '30', amount: '0.072' },
      { kind: 'cached', tokens: 10000, rate: '0.5', amount: '0.01' },
      { kind: 'cacheWrite', tokens: 0, rate: null, amount: '0' },
      { kind: 'cacheWriteLong', tokens: 0, rate: null, amount: '0' },
    ] },
  },
  {
    model: 'gpt-6-luna', tier: 'standard',
    tokens: { input: 2100, output: 1200, cached: 8400, cacheWrite: 0, cacheWriteLong: 0, cacheWriteReported: false },
    detail: { unpricedReason: 'missingRates', pricingModel: 'gpt-6-luna', longContext: false, contextThreshold: null, multiplier: '1', total: null, components: [
      { kind: 'input', tokens: 2100, rate: '2.5', amount: '0.00525' },
      { kind: 'output', tokens: 1200, rate: null, amount: null },
      { kind: 'cached', tokens: 8400, rate: '0.25', amount: '0.0021' },
      { kind: 'cacheWrite', tokens: 0, rate: null, amount: '0' },
      { kind: 'cacheWriteLong', tokens: 0, rate: null, amount: '0' },
    ] },
  },
]
export function previewTraySummary(records: UsageRecord[], service: UsageService, starts: number[], now: number): TraySummary {
  const entries = records.filter(record => record.service === service && record.date <= now)
  const days = new Map<number, UsageRecord[]>()
  for (const record of entries) {
    const start = startOfDay(new Date(record.date * 1000)).getTime() / 1000
    const bucket = days.get(start) ?? []
    bucket.push(record)
    days.set(start, bucket)
  }
  return {
    last24h: summarize(entries.filter(record => record.date >= now - 86400)),
    last30d: summarize(entries.filter(record => record.date >= starts[starts.length - 30])),
    total: summarize(entries),
    days: starts.map(start => summarize(days.get(start) ?? [])),
  }
}
export function previewCostBreakdown(record: UsageRecord): CostBreakdown {
  if (record.service === 'codex') return usageExamples.find(example => example.model === record.model)!.detail
  const unknown = record.model === 'unknown'
  return { unpricedReason: unknown ? 'unknownModel' : record.tokens.outputReported === false ? 'missingTokens' : null, pricingModel: unknown ? null : record.model, longContext: false, contextThreshold: null, multiplier: '1', total: record.cost, components: [
    { kind: 'input', tokens: 2100, rate: unknown ? null : '0.75', amount: unknown ? null : '0.001575' },
    { kind: 'output', tokens: record.tokens.output, rate: unknown ? null : '3.75', amount: unknown || record.tokens.outputReported === false ? null : '0.0045' },
    { kind: 'cached', tokens: 8400, rate: unknown ? null : '0.075', amount: unknown ? null : '0.00063' },
    { kind: 'cacheWrite', tokens: 0, rate: null, amount: '0' },
    { kind: 'cacheWriteLong', tokens: 0, rate: null, amount: '0' },
  ] }
}
export function previewSessionCosts(records: UsageRecord[]): SessionCosts {
  const totals: SessionCosts = {}
  for (const record of records) {
    if (record.cost === null) continue
    for (const part of previewCostBreakdown(record).components) {
      const kind = part.kind === 'cacheWriteLong' ? 'cacheWrite' : part.kind
      if (part.amount === null || (kind === 'cacheWrite' && !record.tokens.cacheWriteReported && !record.tokens.cacheWrite)) continue
      totals[kind] = String(Number(totals[kind] ?? 0) + Number(part.amount))
    }
  }
  return totals
}
export function emptySnapshot(): AppSnapshot {
  return {
    settings: { language: 'system', monitoringEnabled: true, antigravityEnabled: false, antigravitySource: 'cli', antigravityAnnouncementNotifications: false, antigravityShowTray: true, recoveryNotifications: true, lowQuotaNotifications: false, lowQuotaThresholds: { fiveHour: 20, weekly: 20, other: 20 }, resetCreditReminders: false, resetCreditReminderMinutes: [1440], quotaResetReminders: false, quotaResetReminderMinutes: [120], announcementNotifications: false, showTray: true, privacyMode: false, hideDockOnClose: true, cmdQClosesWindow: false, launchAtLogin: false, animations: true, refreshInterval: 60, automaticUpdates: true, todayMetrics: ['tokens'], detailColumns: [...defaultDetailColumns] },
    quota: { planType: null, windows: [], individualLimit: null, credits: null, resetCredits: null, history: {}, error: null, lastSuccess: null, refreshing: false },
    announcements: { events: [], error: null, sourceStatus: null, refreshing: false, lastSuccess: null },
    antigravity: { groups: [], error: null, lastSuccess: null, refreshing: false, requiresAction: false },
    antigravityAnnouncements: { events: [], error: null, sourceStatus: null, refreshing: false, lastSuccess: null },
    usage: { records: [], projectRoots: {}, sessionTitles: {}, codexThreadParents: {}, localCodexThreads: [], warnings: [], scannedAt: null, fileCount: 0, refreshing: false, source: '' },
    prices: [], priceDate: '', updatingPrices: false, priceUpdateError: null, version, platform: 'preview', update: { status: 'idle', version: null, notes: null, error: null, progress: null, canInstall: false }, installedReleaseNotes: null, notificationGuideShown: false,
  }
}
export function previewSnapshot(scanScene: string | null = null): AppSnapshot {
  const state = emptySnapshot()
  const now = Date.now() / 1000
  const sessionTitles: Record<string, string> = {}
  const threads = ['01920a90-10ac-7000-8000-000000000001', '01920b18-22ba-7000-8000-000000000002', '01920c63-34ac-7000-8000-000000000003'] as const
  const records: UsageRecord[] = []
  for (let day = 0; day < 371; day++) {
    if (day % 7 === 6 || day % 11 === 0 && day > 0) continue
    for (let event = 0; event < (day < 7 ? 9 : 2); event++) {
      const date = new Date(); date.setDate(date.getDate() - day); date.setHours(day === 0 ? Math.max(0, date.getHours() - event) : 9 + event, 12, 0, 0)
      const example = usageExamples[(day + event) % usageExamples.length]!
      const session = day === 0 ? threads[Math.floor(event / 3)]! : `sample-${day}-${Math.floor(event / 3)}`
      if (day % 4 !== 3) sessionTitles[session] = ['优化额度卡片', '整理缓存统计', '修复分页交互'][Math.floor(event / 3)]!
      const estimatedDuration = 16 + event, estimatedFirstToken = 1.2
      records.push({ id: `preview-${day}-${event}`, service: 'codex', session, project: `/Projects/${['workspace', 'design-system', 'notes'][event % 3]}`, model: example.model, date: Math.min(now, date.getTime() / 1000), tokens: { ...example.tokens }, reasoningEffort: ['high', 'xhigh', null][event % 3], serviceTier: example.tier, isUSOnly: false, serviceTierReported: true, estimatedDuration, estimatedFirstToken, speed: example.tokens.output / (estimatedDuration - estimatedFirstToken), cost: example.detail.total })
    }
  }
  for (let i = 0; i < 18; i++) {
    const base = records[i]!
    const unknown = i % 3 === 0, incomplete = i % 3 === 2
    records.push({ ...base, reasoningEffort: null, speed: incomplete ? null : 1200 / base.estimatedDuration!, id: `preview-antigravity-${i}`, service: 'antigravity', session: `antigravity-sample-${Math.floor(i / 3)}`, model: unknown ? 'unknown' : 'gemini-3.8-flash', tokens: { input: 2100, output: incomplete ? 0 : 1200, cached: 8400, cacheWrite: 0, cacheWriteLong: 0, inputReported: true, outputReported: !incomplete, cachedReported: true, cacheWriteReported: true }, serviceTier: 'unknown', serviceTierReported: false, cost: unknown || incomplete ? null : '0.006705' })
  }
  state.usage = { records, projectRoots: {}, sessionTitles, codexThreadParents: { [threads[1]]: threads[0], [threads[2]]: threads[1] }, localCodexThreads: [], warnings: [], scannedAt: now, fileCount: 312, refreshing: false, source: '离线示例日志' }
  if (scanScene === 'unscanned' || scanScene === 'first-failure' || scanScene === 'empty') {
    state.usage.records = []
    state.usage.sessionTitles = {}
    state.usage.fileCount = 0
    state.usage.scannedAt = scanScene === 'empty' ? now : null
  }
  if (scanScene === 'interrupted' || scanScene === 'refreshing') {
    state.usage.scannedAt = now - 600
    state.usage.fileCount = 308
  }
  if (scanScene === 'interrupted' || scanScene === 'first-failure') state.usage.warnings = ['用量扫描未完成，请重新扫描。']
  else if (scanScene === 'partial') state.usage.warnings = ['Codex：2 处日志无法读取，统计可能不完整', 'Antigravity：6 条记录缺少部分 Token，汇总仅包含已知计数，费用未知。']
  else if (scanScene === 'titles') state.usage.warnings = ['会话标题索引无法读取，用量统计不受影响。']
  else if (scanScene === 'history-write') state.usage.warnings = ['无法读写用量数据库：database or disk is full']
  else if (scanScene === 'refreshing') state.usage.refreshing = true
  state.quota.windows = [{ id: 'codex:primary:300', bucket: 'codex', name: 'Codex', usedPercent: 28, durationMinutes: 300, resetsAt: now + 12700, label: null }, { id: 'codex:secondary:10080', bucket: 'codex', name: 'Codex', usedPercent: 63, durationMinutes: 10080, resetsAt: now + 276000, label: null }]
  const params = new URLSearchParams(location.search)
  const quotaScene = params.get('quota')
  if (quotaScene === 'weekly-only') state.quota.windows = state.quota.windows.filter(window => window.durationMinutes === 10080)
  for (const window of state.quota.windows) state.quota.history[window.id] = { window, points: Array.from({ length: 32 }, (_, index) => ({ date: now - (31 - index) * 900, usedPercent: index < 12 ? Math.min(100, 60 + index * 5) : Math.max(0, window.usedPercent - (31 - index) * .7), segment: index < 12 ? 1 : 2 })).filter((_, index) => index < 12 || index >= 16) }
  state.settings.antigravityEnabled = true
  state.antigravity = {
    groups: [
      { name: 'Gemini Models', buckets: [
        { id: 'gemini-5h', name: 'Five Hour Limit Remaining', window: '5h', remainingPercent: 76, resetsAt: now + 10800, disabled: false },
        { id: 'gemini-weekly', name: 'Weekly Limit Remaining', window: 'weekly', remainingPercent: 42, resetsAt: now + 250000, disabled: false },
      ] },
      { name: 'Claude and GPT models', buckets: [
        { id: '3p-5h', name: 'Five Hour Limit Remaining', window: '5h', remainingPercent: 0, resetsAt: now + 3000, disabled: false },
        { id: '3p-weekly', name: 'Weekly Limit Remaining', window: 'weekly', remainingPercent: 18, resetsAt: now + 500000, disabled: false },
      ] },
      { name: 'Gemini 4 Argon', buckets: [
        { id: 'gemini-argon-wtu-weekly', name: 'Gemini 4 Argon Weekly Limit', window: 'weekly', remainingPercent: 53, resetsAt: now + 100000, disabled: false },
      ] },
      { name: '新增分组（离线示例）', buckets: [
        { id: 'preview-unreported', name: '未报告窗口类型', window: null, remainingPercent: null, resetsAt: null, disabled: false },
      ] },
    ], error: null, lastSuccess: now, refreshing: false, requiresAction: false,
  }
  state.quota.planType = 'pro'
  state.quota.lastSuccess = now
  state.quota.credits = { kind: 'balance', balance: '125.5' }
  const cards = params.get('cards')
  const expiries: Record<string, (number | null)[]> = {
    none: [], single: [21600], simultaneous: [2400, 2400, 360000],
    later: [172800], expired: [-3600], partial: [null, 64800],
  }
  const remaining = expiries[cards ?? ''] ?? [2400, 64800, 360000]
  state.quota.resetCredits = {
    availableCount: cards === 'partial' ? 3 : remaining.length,
    credits: remaining.map((seconds, index) => ({ id: `sample-credit-${index}`, resetType: 'codexRateLimits', status: 'available', expiresAt: seconds === null ? null : now + seconds })),
  }
  state.prices = Object.values(officialPrices).map(price => price.service === 'codex' && price.model === 'gpt-6-luna'
    ? { ...price, rates: { ...price.rates, input: '2.5', cached: '0.25', output: null } }
    : price)
  state.prices.push({ model: 'unknown', service: 'antigravity', rates: { input: null, output: null, cached: null, cacheWrite: null, cacheWriteLong: null }, contextThreshold: null, longContextRates: null, fastMultiplier: null, ultrafastMultiplier: null })
  // Explicit offline scenes exercise the displayed states without starting a local CLI.
  if (quotaScene === 'individual-limit') {
    state.quota.windows = []
    state.quota.history = {}
    state.quota.credits = null
    state.quota.resetCredits = null
    state.quota.individualLimit = { remainingPercent: 72, resetsAt: now + 604800 }
  } else if (quotaScene === 'account') {
    state.quota.individualLimit = { remainingPercent: 65, resetsAt: now + 604800 }
    state.quota.credits = { kind: 'balance', balance: '1234567890.123456' }
    state.quota.windows[0]!.usedPercent = 0
    state.quota.windows[1]!.usedPercent = 93
    state.quota.windows[1]!.resetsAt = null
  } else if (quotaScene === 'stale') {
    state.quota.error = 'Codex 网络连接失败，请检查网络。'
    state.quota.retrySeconds = 60
    state.quota.lastSuccess = now - 600
  } else if (quotaScene === 'refreshing') state.quota.refreshing = true
  const antigravityScene = params.get('antigravity')
  if (antigravityScene === 'weekly-only') {
    state.antigravity.groups = state.antigravity.groups.slice(0, 2).map(group => ({ ...group, buckets: group.buckets.filter(bucket => bucket.window === 'weekly') }))
  } else if (antigravityScene === 'stale') {
    state.antigravity.error = 'Antigravity 网络连接失败，请检查网络。'
    state.antigravity.retrySeconds = 60
    state.antigravity.lastSuccess = now - 600
  } else if (antigravityScene === 'refreshing') state.antigravity.refreshing = true
  else if (['empty', 'disabled', 'missing-cli', 'initial-loading'].includes(antigravityScene ?? '')) {
    state.settings.antigravityEnabled = antigravityScene !== 'disabled'
    state.antigravity = {
      groups: [], lastSuccess: null,
      error: antigravityScene === 'missing-cli' ? '未找到 Antigravity CLI。请先安装并登录 agy；自定义位置可通过 CODEX_QUOTA_AGY 指定。' : null,
      refreshing: antigravityScene === 'initial-loading', requiresAction: antigravityScene === 'missing-cli',
    }
  }
  state.priceDate = '离线示例'
  return state
}

// Only fixture data goes through this projection. Real session titles and provider labels are verbatim.
export function localizePreview(state: AppSnapshot, translate: (key: Message) => string): AppSnapshot {
  const titles: Record<string, string> = {
    '优化额度卡片': translate('优化额度卡片'),
    '整理缓存统计': translate('整理缓存统计'),
    '修复分页交互': translate('修复分页交互'),
  }
  return {
    ...state,
    priceDate: translate('离线示例'),
    usage: {
      ...state.usage,
      source: translate('离线示例日志'),
      sessionTitles: Object.fromEntries(Object.entries(state.usage.sessionTitles).map(([id, title]) => [id, titles[title] ?? title])),
    },
    antigravity: {
      ...state.antigravity,
      groups: state.antigravity.groups.map(group => group.name === '新增分组（离线示例）' ? {
        name: translate('新增分组（离线示例）'),
        buckets: group.buckets.map(bucket => ({ ...bucket, name: translate('未报告窗口类型') })),
      } : group),
    },
  }
}

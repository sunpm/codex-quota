import type { Message } from './i18n'
import { defaultDetailColumns } from './detail-columns'
import type { AppSnapshot, CostBreakdown, SessionCosts, TraySummary, UsageRecord, UsageService, UsageTokens } from '@/types'
import { shiftDay, startOfDay, summarize } from './usage'
import officialPrices from '../../crates/quota-core/src/official-pricing.json'
import { version } from '../../package.json'
const usageExamples: { model: string; tokens: UsageTokens; tier: string; detail: CostBreakdown }[] = [
  {
    model: 'gpt-6.1-sol', tier: 'standard',
    tokens: { input: 2400, output: 250, cached: 120000, cacheWrite: 0, cacheWriteLong: 0, cacheWriteReported: false },
    detail: { unpricedReason: null, pricingModel: 'gpt-6.1-sol', longContext: false, contextThreshold: 272000, multiplier: '1', total: '0.0193', components: [
      { kind: 'input', tokens: 2400, rate: '2', amount: '0.0048' },
      { kind: 'output', tokens: 250, rate: '10', amount: '0.0025' },
      { kind: 'cached', tokens: 120000, rate: '0.1', amount: '0.012' },
      { kind: 'cacheWrite', tokens: 0, rate: null, amount: '0' },
      { kind: 'cacheWriteLong', tokens: 0, rate: null, amount: '0' },
    ] },
  },
  {
    model: 'gpt-6.1-terra', tier: 'fast',
    tokens: { input: 6000, output: 250, cached: 300000, cacheWrite: 0, cacheWriteLong: 0, cacheWriteReported: false },
    detail: { unpricedReason: null, pricingModel: 'gpt-6.1-terra', longContext: true, contextThreshold: 272000, multiplier: '2', total: '0.08775', components: [
      { kind: 'input', tokens: 6000, rate: '2', amount: '0.024' },
      { kind: 'output', tokens: 250, rate: '7.5', amount: '0.00375' },
      { kind: 'cached', tokens: 300000, rate: '0.1', amount: '0.06' },
      { kind: 'cacheWrite', tokens: 0, rate: null, amount: '0' },
      { kind: 'cacheWriteLong', tokens: 0, rate: null, amount: '0' },
    ] },
  },
  {
    model: 'gpt-6-luna', tier: 'standard',
    tokens: { input: 2400, output: 250, cached: 60000, cacheWrite: 0, cacheWriteLong: 0, cacheWriteReported: false },
    detail: { unpricedReason: 'missingRates', pricingModel: 'gpt-6-luna', longContext: false, contextThreshold: null, multiplier: '1', total: null, components: [
      { kind: 'input', tokens: 2400, rate: '2.5', amount: '0.006' },
      { kind: 'output', tokens: 250, rate: null, amount: null },
      { kind: 'cached', tokens: 60000, rate: '0.25', amount: '0.015' },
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
    { kind: 'cached', tokens: record.tokens.cached, rate: unknown ? null : '0.075', amount: unknown ? null : '0.00063' },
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
    settings: { language: 'system', monitoringEnabled: true, antigravityEnabled: false, antigravitySource: 'cli', antigravityAnnouncementNotifications: false, antigravityShowTray: true, recoveryNotifications: true, lowQuotaNotifications: false, lowQuotaThresholds: { fiveHour: 20, weekly: 20, other: 20 }, resetCreditReminders: false, resetCreditReminderMinutes: [1440], quotaResetReminders: false, quotaResetReminderMinutes: [120], announcementNotifications: false, showTray: true, privacyMode: false, hideDockOnClose: true, cmdQClosesWindow: false, launchAtLogin: false, animations: true, refreshInterval: 60, automaticUpdates: true, todayMetrics: ['tokens'], trayTodayMetrics: [], detailColumns: [...defaultDetailColumns] },
    quota: { planType: null, windows: [], individualLimit: null, credits: null, resetCredits: null, history: {}, error: null, lastSuccess: null, refreshing: false },
    announcements: { events: [], error: null, sourceStatus: null, refreshing: false, lastSuccess: null },
    antigravity: { groups: [], error: null, lastSuccess: null, refreshing: false, requiresAction: false },
    antigravityAnnouncements: { events: [], error: null, sourceStatus: null, refreshing: false, lastSuccess: null },
    usage: { records: [], projectRoots: {}, sessionTitles: {}, codexThreadParents: {}, localCodexThreads: [], warnings: [], scannedAt: null, fileCount: 0, refreshing: false, source: '' },
    prices: [], priceDate: '', updatingPrices: false, priceUpdateError: null, version, platform: 'preview', update: { status: 'idle', version: null, publishedAt: null, notes: null, error: null, canInstall: false, downloadedBytes: 0, totalBytes: null }, installedReleaseNotes: null, notificationGuideShown: false,
  }
}
export function previewSnapshot(scanScene: string | null = null): AppSnapshot {
  const state = emptySnapshot()
  const now = Date.now() / 1000
  const sessionTitles: Record<string, string> = {}
  const threads = ['01920a90-10ac-7000-8000-000000000001', '01920b18-22ba-7000-8000-000000000002', '01920c63-34ac-7000-8000-000000000003'] as const
  const records: UsageRecord[] = []
  // 固定种子重排活跃日和时段，只保留取整后的用量分布。
  let seed = 42
  const random = () => (seed = seed * 16807 % 2147483647) / 2147483647
  for (let day = 0; day < 371; day++) {
    if (day > 1 && random() < .12) continue
    const count = day === 0 ? 24 : [1, 3, 6, 11, 30][Math.floor(random() * 5)]
    for (let event = 0; event < count; event++) {
      const date = new Date(now * 1000)
      date.setDate(date.getDate() - day)
      const slot = random()
      const hour = slot < .05 ? 0 : slot < .35 ? 6 : slot < .85 ? 12 : 18
      if (day === 0) {
        const elapsed = date.getHours() * 60 + date.getMinutes()
        const offset = event < 8 ? event * 5 : 40 + (event - 8) * 37
        date.setHours(0, elapsed - Math.min(offset, Math.floor(elapsed * event / count)), 0, 0)
      }
      else date.setHours(hour + Math.floor(random() * 6), Math.floor(random() * 60), 0, 0)
      const sample = random()
      const example = usageExamples[(day === 0 && event === 1) || sample < .12 ? 1 : sample < .26 ? 2 : 0]
      const group = Math.floor(event / 8)
      const session = day === 0 ? threads[group] : `sample-${day}-${group}`
      const project = (day + group) % 3
      if (day % 4 !== 3) sessionTitles[session] = ['优化额度卡片', '整理缓存统计', '修复分页交互'][project]
      const estimatedFirstToken = 1 + random() * 4
      const estimatedDuration = estimatedFirstToken + 2 + random() * 6
      records.push({
        id: `preview-${day}-${event}`, service: 'codex', session,
        project: `/Projects/${['workspace', 'design-system', 'notes'][project]}`,
        model: example.model, date: date.getTime() / 1000, tokens: { ...example.tokens },
        reasoningEffort: ['high', 'xhigh', null][event % 3], serviceTier: example.tier,
        isUSOnly: false, serviceTierReported: true, estimatedDuration, estimatedFirstToken,
        speed: example.tokens.output / (estimatedDuration - estimatedFirstToken), cost: example.detail.total,
      })
    }
  }
  for (let i = 0; i < 18; i++) {
    const base = records[i < 6 ? i : i * 8]!
    const unknown = i % 3 === 0, incomplete = i >= 6 && i % 3 === 2
    const output = incomplete ? 0 : unknown ? 4800 : 1200
    const estimatedDuration = base.estimatedDuration! * (unknown ? 12 : 1)
    records.push({ ...base, estimatedDuration, reasoningEffort: null, speed: incomplete ? null : output / estimatedDuration, id: `preview-antigravity-${i}`, service: 'antigravity', session: `antigravity-sample-${Math.floor(i / 3)}`, model: unknown ? 'unknown' : 'gemini-3.8-flash', tokens: { input: 2100, output, cached: unknown ? 900 : 8400, cacheWrite: 0, cacheWriteLong: 0, inputReported: true, outputReported: !incomplete, cachedReported: true, cacheWriteReported: true }, serviceTier: 'unknown', serviceTierReported: false, cost: unknown || incomplete ? null : '0.006705' })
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
  if (quotaScene === 'reset' || quotaScene === 'limited') {
    state.quota.windows[0].resetsAt = now + (quotaScene === 'reset' ? -60 : 6)
  }
  const sampledAt = quotaScene === 'reset' ? now - 120 : quotaScene === 'limited' ? now - 60 : quotaScene === 'stale' ? now - 600 : now
  const today = startOfDay(new Date(now * 1000))
  const midnight = (offset: number) => shiftDay(today, offset).getTime() / 1000
  for (const window of state.quota.windows) {
    const points = Array.from({ length: 32 }, (_, index) => ({
      date: sampledAt - (31 - index) * 900,
      usedPercent: index < 12 ? Math.min(100, 60 + index * 5) : Math.max(0, window.usedPercent - (31 - index) * .7),
      segment: index < 12 ? 10 : 11,
      resetsAt: index < 12 ? undefined : window.resetsAt ?? undefined,
    })).filter((_, index) => index < 12 || index >= 16)
    if (window.durationMinutes === 300) {
      points.unshift(...[
        [-6, 9, 63], [-4, 7, 80], [-4, 12, 52], [-3, 10, 54], [-2, 8, 36], [-1, 7, 84],
      ].flatMap(([day, hour, used], index) => {
        const date = midnight(day) + hour * 3600
        const cycle = { segment: index + 3, resetsAt: date + 18000 }
        return [{ ...cycle, date, usedPercent: 0 }, { ...cycle, date: date + 14400, usedPercent: used }]
      }))
    } else {
      points.unshift(...[
        [-6, 0, 2], [-6, 720, 10], [-6, 1439, 10], [-5, 1, 10], [-5, 1439, 20],
        [-4, 1, 26], [-4, 60, 31], [-3, 0, 31], [-2, 0, 40], [-1, 0, 40], [-1, 720, 51],
      ].map(([day, minute, usedPercent]) => ({ date: midnight(day) + minute * 60, usedPercent, segment: 3, resetsAt: midnight(-1) + 46800 })))
    }
    state.quota.history[window.id] = { window, points }
  }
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
  state.quota.lastSuccess = sampledAt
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
  } else if (quotaScene === 'limited') {
    state.quota.error = '服务请求过于频繁。'
    state.quota.retry = { at: now + 18, limited: true }
  } else if (quotaScene === 'stale') {
    state.quota.error = 'Codex 网络连接失败，请检查网络。'
    state.quota.retry = { at: now + 60, limited: false }
  } else if (quotaScene === 'refreshing') state.quota.refreshing = true
  const antigravityScene = params.get('antigravity')
  if (antigravityScene === 'weekly-only') {
    state.antigravity.groups = state.antigravity.groups.slice(0, 2).map(group => ({ ...group, buckets: group.buckets.filter(bucket => bucket.window === 'weekly') }))
  } else if (antigravityScene === 'reset') {
    state.antigravity.groups[1].buckets[0].resetsAt = now - 60
  } else if (antigravityScene === 'limited') {
    state.antigravity.groups = []
    state.antigravity.lastSuccess = null
    state.antigravity.retry = { at: now + 18, limited: true }
  } else if (antigravityScene === 'stale') {
    state.antigravity.error = 'Antigravity 网络连接失败，请检查网络。'
    state.antigravity.retry = { at: now + 60, limited: false }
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

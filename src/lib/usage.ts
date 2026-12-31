import { locale, t } from '@/lib/i18n'
import { addDays, formatDate, startOf, trimDecimalZeros } from '@pmun/utils'
import type { AntigravityBucket, AppSnapshot, UsageRecord, UsageSummary, Metric, CostComponent, QuotaSeries, ResetCredit, SessionCosts, SessionTokenKind } from '@/types'
import { numberOptions } from './number-format'

export const unpricedReasons = {
  unknownModel: '日志未报告模型',
  missingTokens: '日志缺少所需 Token 数',
  unknownCacheDuration: '缓存写入时长未报告',
  unsupportedTier: '计费档位不受支持',
  missingRates: '缺少所需单价',
  missingLongContextRates: '缺少长上下文单价',
  missingMultiplier: '缺少档位倍率',
} as const

export const serviceName = (service: string) => service === 'codex' ? 'Codex' : service === 'antigravity' ? 'Antigravity' : t('全部服务')
export const isUnknownModel = (model: string) => model === 'unknown' || model === '未知模型'
export const modelName = (model: string) => isUnknownModel(model) ? t('未知模型') : model
export const knownTokens = (record: UsageRecord) => record.tokens.inputReported !== false && record.tokens.outputReported !== false && record.tokens.cachedReported !== false

export function reportedTokenCount(record: UsageRecord, kind: CostComponent['kind']): number | null {
  const reported = kind === 'cacheWrite' || kind === 'cacheWriteLong'
    ? record.tokens.cacheWriteReported === true || record.tokens.cacheWrite > 0
    : record.tokens[`${kind}Reported`] !== false
  return reported ? record.tokens[kind] : null
}
export const tokenCount = (record: UsageRecord) => record.tokens.input + record.tokens.output + record.tokens.cached + record.tokens.cacheWrite
export function cacheHitRate(tokens: Pick<UsageRecord['tokens'], 'input' | 'cached' | 'cacheWrite'>) {
  const incoming = tokens.input + tokens.cached + tokens.cacheWrite
  return incoming ? tokens.cached / incoming : null
}
export const shortTokens = (value: number) => value.toLocaleString(locale.value, numberOptions('tokens', value))
export const dateText = (seconds: number | null | undefined, full = false) => seconds == null ? '—' : new Date(seconds * 1000).toLocaleString(locale.value, { month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit', ...(full ? { year: 'numeric', second: '2-digit' } : {}) })
export const dayKey = (date: Date) => formatDate(date, 'YYYY-MM-DD')
export function dateTimeKey(date: Date, precise = false) {
  let value = `${dayKey(date)}T${String(date.getHours()).padStart(2, '0')}:${String(date.getMinutes()).padStart(2, '0')}`
  if (precise && (date.getSeconds() || date.getMilliseconds())) {
    value += `:${String(date.getSeconds()).padStart(2, '0')}`
    if (date.getMilliseconds()) value += `.${String(date.getMilliseconds()).padStart(3, '0')}`
  }
  return value
}
export const startOfDay = (date: Date) => startOf(date, 'day')
export const shiftDay = (date: Date, days: number) => addDays(date, days)
export const basename = (path: string) => path.split(/[\\/]/).filter(Boolean).at(-1) || t('未知项目')

// Rust Decimal has at most 28 fractional digits; aggregation keeps that precision until display.
const decimalScale = 10n ** 28n
export function sumCosts(records: UsageRecord[]) {
  const amount = records.reduce((sum, record) => {
    if (record.cost == null) return sum
    const [whole = '0', fraction = ''] = record.cost.split('.')
    return sum + BigInt(whole) * decimalScale + BigInt(fraction.padEnd(28, '0'))
  }, 0n)
  return `${amount / decimalScale}.${String(amount % decimalScale).padStart(28, '0')}`
}
export interface Summary { tokens: number; input: number; output: number; cached: number; cacheWrite: number; count: number; sessions: number; amount: string; priced: number; unpriced: number; hitRate: number | null; incomplete: number; inputKnown: boolean; outputKnown: boolean; cachedKnown: boolean; cacheWriteKnown: boolean }
export function summarize(records: UsageRecord[]): Summary {
  const result: Summary = { tokens: 0, input: 0, output: 0, cached: 0, cacheWrite: 0, count: records.length, sessions: 0, amount: sumCosts(records), priced: 0, unpriced: 0, hitRate: null, incomplete: 0, inputKnown: true, outputKnown: true, cachedKnown: true, cacheWriteKnown: records.length > 0 }
  const sessions = new Set<string>()
  for (const entry of records) {
    const { tokens } = entry
    if (entry.cost != null) result.priced++
    if (!knownTokens(entry)) result.incomplete++
    result.inputKnown &&= tokens.inputReported !== false
    result.outputKnown &&= tokens.outputReported !== false
    result.cachedKnown &&= tokens.cachedReported !== false
    result.cacheWriteKnown &&= tokens.cacheWriteReported === true || tokens.cacheWrite > 0
    sessions.add(`${entry.service}:${entry.session}`)
    result.input += tokens.input
    result.output += tokens.output
    result.cached += tokens.cached
    result.cacheWrite += tokens.cacheWrite
  }
  result.sessions = sessions.size
  result.unpriced = result.count - result.priced
  result.tokens = result.input + result.output + result.cached + result.cacheWrite
  result.hitRate = result.incomplete ? null : cacheHitRate(result)
  return result
}
export function tokenCategories() {
  return [
    { kind: 'input', label: t('新增输入'), color: '#3386fa' },
    { kind: 'output', label: t('输出'), color: '#9354fa' },
    { kind: 'cached', label: t('缓存命中'), color: '#00bba5' },
    { kind: 'cacheWrite', label: t('缓存写入'), color: '#ff9d08' },
  ] as const
}
export function categoryTokens(summary: Summary, kind: SessionTokenKind) {
  return summary[`${kind}Known`] || summary[kind] ? summary[kind] : null
}
export function tokenParts(summary: Summary) {
  return tokenCategories().map(part => {
    const value = categoryTokens(summary, part.kind)
    return { ...part, value, text: value?.toLocaleString(locale.value) ?? '—' }
  })
}
export function costParts(summary: Summary, costs?: SessionCosts) {
  const sum = Number(summary.amount)
  return tokenCategories().map(part => {
    const amount = costs?.[part.kind]
    const value = amount == null ? null : Number(amount)
    return { ...part, value, share: sum && value !== null ? value / sum : null }
  })
}
export const costLabel = (_summary?: Summary) => t('估算费用')
export const costColumnLabel = (_summary?: Summary) => t('估算费用')
export function money(amount: string | number | null) {
  if (amount === null) return t('未定价')
  const value = Number(amount)
  return value.toLocaleString(locale.value, numberOptions('money', value))
}
export const summaryAmount = (summary: UsageSummary) => summary.count && !summary.priced ? null : Number(summary.amount)
export const summaryMoney = (summary: UsageSummary) => money(summaryAmount(summary))
export const exactMoney = (amount: string | null) => amount == null ? t('未定价') : `$${trimDecimalZeros(amount)}`
export const costTooltip = (summary: UsageSummary) => summary.count && !summary.priced ? t('未定价') : exactMoney(summary.amount)
export const costCardTitle = (_summary?: Summary) => t('API 等价估算，非订阅账单。')
export function compareSummaries(a: UsageSummary, b: UsageSummary, metric: Metric) {
  if (metric === 'tokens') return b.tokens - a.tokens
  const aCost = Number(a.amount), bCost = Number(b.amount)
  if (aCost !== bCost) return bCost - aCost
  if ((a.unpriced > 0) !== (b.unpriced > 0)) return a.unpriced > 0 ? -1 : 1
  return b.tokens - a.tokens
}
export function billingTier(record: UsageRecord) {
  switch (record.serviceTier.toLowerCase()) {
    case 'standard': case 'default': case 'auto': return 'Standard'
    case 'fast': case 'priority': return 'Fast'
    case 'ultrafast': return 'Ultrafast'
    default: return 'unknown'
  }
}
export function billingTierLabel(record: UsageRecord) {
  const tier = billingTier(record)
  if (tier === 'unknown') return t('{tier}（未知档位）', { tier: record.serviceTier || t('未知') })
  return tier === 'Standard' && record.serviceTierReported !== true ? t('{tier}（估算）', { tier }) : tier
}
export const metricValue = (summary: UsageSummary, metric: Metric) => metric === 'tokens' ? summary.tokens : Number(summary.amount)
export function metricShare(part: UsageSummary, whole: UsageSummary, metric: Metric) {
  const denominator = metricValue(whole, metric)
  return denominator && (metric === 'tokens' || part.priced) ? metricValue(part, metric) / denominator : null
}
export const percent = (value: number | null) => value == null ? '—' : value.toLocaleString(locale.value, numberOptions('rate', value))
export function availableResetCredits(resetCredits: AppSnapshot['quota']['resetCredits']) {
  if (!resetCredits?.availableCount || !resetCredits.credits) return []
  return resetCredits.credits
    .filter(credit => credit.status === 'available' && credit.resetType === 'codexRateLimits')
    .sort((a, b) => (a.expiresAt ?? Infinity) - (b.expiresAt ?? Infinity))
}
export function nextCreditExpiry(credits: ResetCredit[], now: number) {
  const expiresAt = credits.find(credit => credit.expiresAt !== null && credit.expiresAt > now)?.expiresAt
  if (expiresAt == null) return null
  const tone = deadlineTone(expiresAt, now)
  const count = credits.filter(credit => credit.expiresAt === expiresAt).length
  const time = compactCountdown(expiresAt, now)
  return { expiresAt, tone, summary: t(count === 1 ? '1 张将在 {time}后到期' : '{count} 张将在 {time}后到期', { count, time }) }
}
export function deadlineTone(deadline: number | null, now: number) {
  if (deadline === null) return undefined
  const remaining = deadline - now
  return remaining > 86400 ? 'normal' : remaining > 21600 ? 'warning' : remaining > 3600 ? 'urgent' : 'critical'
}
type CountdownPart = { value: number; unit: string; padded?: boolean }
export function countdown(resetsAt: number | null, now: number): string | CountdownPart[] {
  if (resetsAt == null) return t('重置时间未知')
  const remaining = Math.max(0, Math.ceil(resetsAt - now))
  if (!remaining) return t('等待实际重置')
  const days = Math.floor(remaining / 86400)
  const hours = Math.floor(remaining / 3600)
  const minutes = Math.floor(remaining / 60)
  const seconds = remaining % 60
  if (remaining > 86400) return [{ value: days, unit: t('天') }, { value: hours % 24, unit: t('小时') }]
  if (remaining > 3600) return [{ value: hours, unit: t('小时') }, { value: minutes % 60, unit: t('分'), padded: true }]
  const secondPart = { value: seconds, unit: t('秒'), padded: true }
  return minutes ? [{ value: minutes, unit: t('分') }, secondPart] : [secondPart]
}
export function compactCountdown(deadline: number, now: number) {
  const parts = countdown(deadline, now)
  if (typeof parts === 'string') return parts
  return parts.map(part => `${part.padded ? String(part.value).padStart(2, '0') : part.value}${part.unit}`).join(locale.value === 'en' ? ' ' : '')
}
export function countdownTickMs(deadlines: (number | null | undefined)[], now: number) {
  let delay = Infinity
  for (const deadline of deadlines) {
    if (deadline == null) continue
    const remaining = Math.ceil(deadline - now)
    if (remaining <= 0) continue
    if (remaining <= 3600) return 1000
    if (remaining <= 86400) delay = Math.min(delay, Math.min(60, remaining - 3600, remaining % 60 || 60) * 1000)
    else if (remaining <= 7 * 86400) delay = Math.min(delay, Math.min(3600, remaining - 86400, remaining % 3600 || 3600) * 1000)
    else delay = Math.min(delay, Math.min(86400, remaining - 7 * 86400) * 1000)
  }
  return Number.isFinite(delay) ? Math.max(1000, delay) : null
}
export function quotaLabel(minutes: number | null, label: string | null) {
  if (label !== null) return label
  if (!minutes) return t('额度')
  if (minutes % 1440 === 0) return t('{count} 天额度', { count: minutes / 1440 })
  if (minutes % 60 === 0) return t('{count} 小时额度', { count: minutes / 60 })
  return t('{count} 分钟额度', { count: minutes })
}

export function quotaExpired(resetsAt: number | null, now: number) {
  return resetsAt !== null && resetsAt <= now
}

export function visibleBucket(bucket: AntigravityBucket, now: number) {
  const expired = quotaExpired(bucket.resetsAt, now)
  const remainingPercent = expired || bucket.disabled ? null : bucket.remainingPercent
  const empty = bucket.disabled ? t('未启用') : expired ? '—' : t('未知')
  return { ...bucket, remainingPercent, expired, empty }
}

export function dailyQuotaUsage({ points }: QuotaSeries, midnight: number, end = Infinity): string {
  const first = points.findIndex(point => point.date >= midnight)
  if (first < 0 || points[first].date >= end) return '—'

  let used = 0
  let complete = points[first].date === midnight
  let endKnown = end === Infinity
  for (let i = first; i < points.length; i++) {
    const point = points[i]
    const previous = points[i - 1]
    if (!previous || point.date === midnight) continue
    if (previous.date >= end) break
    const increase = point.usedPercent - previous.usedPercent
    const sameCycle = point.segment === previous.segment ||
      (point.resetsAt !== undefined && point.resetsAt === previous.resetsAt && increase >= 0)
    // 零点读数可作为前一天的终点。跨零点有增量时，无法确定其中多少发生在前一天。
    if (point.date > end) {
      endKnown = sameCycle && increase === 0
      break
    }
    if (point.date === end) endKnown = true
    if (sameCycle) {
      if (previous.date >= midnight) used += increase
      // 跨零点的增量无法按日拆分，只有持平的读数能确定零点基线。
      else if (increase === 0) complete = true
      continue
    }

    if (previous.date >= midnight) complete = false
    // 日内确认提前重置后，新周期已用量全部属于当天；缺少证据时只能确认净增量。
    const scheduledReset = previous.resetsAt !== undefined && point.resetsAt !== undefined &&
      previous.resetsAt >= midnight && previous.resetsAt < end && previous.resetsAt <= point.date && point.resetsAt > previous.resetsAt
    if (scheduledReset || (point.startsNewCycle && previous.date >= midnight)) {
      used += point.usedPercent
    } else if (previous.date >= midnight) {
      used += Math.max(0, increase)
    }
  }
  if (used > 0 && used < 0.1) return '>0%'
  if (complete && endKnown) return `${used.toLocaleString(locale.value, { maximumFractionDigits: 1 })}%`
  if (used === 0) return '—'
  return `≥${Math.floor(used * 10) / 10}%`
}

export function tokenCoverage(tokens: number, unpricedTokens: number) {
  if (!tokens) return '—'
  const ratio = (tokens - unpricedTokens) / tokens
  if (unpricedTokens && ratio >= 0.9995) return '<100%'
  if (ratio > 0 && ratio < 0.0005) return '<0.1%'
  return percent(ratio)
}

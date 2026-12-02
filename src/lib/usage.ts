import { locale, t } from '@/lib/i18n'
import { addDays, formatDate, startOf, trimDecimalZeros } from '@pmun/utils'
import type { UsageRecord, MinuteUsage, Metric, CostComponent, QuotaSeries } from '@/types'
import { numberOptions } from './number-format'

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
export type UsageEntry = UsageRecord | MinuteUsage
export const usageDate = (entry: UsageEntry) => 'minute' in entry ? entry.minute : entry.date
export function sumCosts(records: UsageEntry[]) {
  const amount = records.reduce((sum, record) => {
    const cost = 'minute' in record ? record.amount : record.cost
    if (cost == null) return sum
    const [whole = '0', fraction = ''] = cost.split('.')
    return sum + BigInt(whole) * decimalScale + BigInt(fraction.padEnd(28, '0'))
  }, 0n)
  return `${amount / decimalScale}.${String(amount % decimalScale).padStart(28, '0')}`
}
export interface Summary { tokens: number; input: number; output: number; cached: number; cacheWrite: number; count: number; sessions: number; amount: string; priced: number; unpriced: number; hitRate: number | null; incomplete: number; inputKnown: boolean; outputKnown: boolean; cachedKnown: boolean; cacheWriteKnown: boolean }
export function summarize(records: UsageEntry[]): Summary {
  const result: Summary = { tokens: 0, input: 0, output: 0, cached: 0, cacheWrite: 0, count: 0, sessions: 0, amount: sumCosts(records), priced: 0, unpriced: 0, hitRate: null, incomplete: 0, inputKnown: true, outputKnown: true, cachedKnown: true, cacheWriteKnown: records.length > 0 }
  const sessions = new Set<string>()
  for (const entry of records) {
    if ('minute' in entry) {
      result.count += entry.count
      result.priced += entry.priced
      result.incomplete += entry.incomplete
      result.inputKnown &&= entry.inputKnown
      result.outputKnown &&= entry.outputKnown
      result.cachedKnown &&= entry.cachedKnown
      result.cacheWriteKnown &&= entry.cacheWriteKnown
    } else {
      result.count++
      if (entry.cost != null) result.priced++
      if (!knownTokens(entry)) result.incomplete++
      result.inputKnown &&= entry.tokens.inputReported !== false
      result.outputKnown &&= entry.tokens.outputReported !== false
      result.cachedKnown &&= entry.tokens.cachedReported !== false
      result.cacheWriteKnown &&= entry.tokens.cacheWriteReported === true || entry.tokens.cacheWrite > 0
      sessions.add(`${entry.service}:${entry.session}`)
    }
    const tokens = 'minute' in entry ? entry : entry.tokens
    result.input += tokens.input
    result.output += tokens.output
    result.cached += tokens.cached
    result.cacheWrite += tokens.cacheWrite
  }
  result.sessions = sessions.size
  result.unpriced = result.count - result.priced
  result.tokens = result.input + result.output + result.cached + result.cacheWrite
  const incoming = result.input + result.cached + result.cacheWrite
  result.hitRate = incoming && !result.incomplete ? result.cached / incoming : null
  return result
}
export const costLabel = (_summary?: Summary) => t('估算费用')
export const costColumnLabel = (_summary?: Summary) => t('估算费用')
export function money(amount: string | number | null) {
  if (amount === null) return t('未定价')
  const value = Number(amount)
  return value.toLocaleString(locale.value, numberOptions('money', value))
}
export const summaryAmount = (summary: Summary) => summary.count && !summary.priced ? null : Number(summary.amount)
export const summaryMoney = (summary: Summary) => money(summaryAmount(summary))
export const exactMoney = (amount: string | null) => amount == null ? t('未定价') : `$${trimDecimalZeros(amount)}`
export const costTooltip = (summary: Summary) => summary.count && !summary.priced ? t('未定价') : exactMoney(summary.amount)
export const costCardTitle = (_summary?: Summary) => t('API 等价估算，非订阅账单。')
export function compareSummaries(a: Summary, b: Summary, metric: Metric) {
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
export const metricValue = (summary: Summary, metric: Metric) => metric === 'tokens' ? summary.tokens : Number(summary.amount)
export function metricShare(part: Summary, whole: Summary, metric: Metric) {
  const denominator = metricValue(whole, metric)
  return denominator && (metric === 'tokens' || part.priced) ? metricValue(part, metric) / denominator : null
}
export const percent = (value: number | null) => value == null ? '—' : value.toLocaleString(locale.value, numberOptions('rate', value))
type CountdownPart = { value: number; unit: string; padded?: boolean }
export function countdown(resetsAt: number | null, now: number): string | CountdownPart[] {
  if (resetsAt == null) return t('重置时间未知')
  const remaining = Math.max(0, Math.ceil(resetsAt - now))
  if (!remaining) return t('等待实际重置')
  if (remaining > 7 * 86400) return ''
  const days = Math.floor(remaining / 86400)
  const hours = Math.floor(remaining / 3600)
  const minutes = Math.floor(remaining / 60)
  const seconds = remaining % 60
  if (remaining > 86400) return [{ value: days, unit: t('天') }, { value: hours % 24, unit: t('小时') }]
  if (remaining > 3600) return [{ value: hours, unit: t('小时') }, { value: minutes % 60, unit: t('分'), padded: true }]
  const secondPart = { value: seconds, unit: t('秒'), padded: true }
  return minutes ? [{ value: minutes, unit: t('分') }, secondPart] : [secondPart]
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

export function dailyQuotaUsage({ points }: QuotaSeries, midnight: number): string {
  const first = points.findIndex(point => point.date >= midnight)
  if (first < 0) return '—'

  let used = 0
  let complete = points[first].date === midnight
  for (let i = first; i < points.length; i++) {
    const point = points[i]
    const previous = points[i - 1]
    if (!previous) continue
    const increase = point.usedPercent - previous.usedPercent
    const sameCycle = point.segment === previous.segment ||
      (point.resetsAt !== undefined && point.resetsAt === previous.resetsAt && increase >= 0)
    if (sameCycle) {
      if (previous.date >= midnight) used += increase
      // 跨零点的增量无法按日拆分，只有持平的读数能确定零点基线。
      else if (increase === 0) complete = true
      continue
    }

    if (previous.date >= midnight) complete = false
    if (previous.resetsAt !== undefined && point.resetsAt !== undefined &&
        previous.resetsAt >= midnight && previous.resetsAt <= point.date && point.resetsAt > previous.resetsAt) {
      used += point.usedPercent
    } else if (previous.date >= midnight) {
      used += Math.max(0, increase)
    }
  }
  if (complete) return `${used.toLocaleString(locale.value, { maximumFractionDigits: 1 })}%`
  if (used === 0) return '—'
  return used < 0.1 ? '>0%' : `≥${Math.floor(used * 10) / 10}%`
}

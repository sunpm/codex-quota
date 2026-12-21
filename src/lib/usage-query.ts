import type { ModelPerformance, RecordFilter } from './usage-performance'
import { shallowRef, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import type { AppSnapshot, CostBreakdown, SessionCosts, UsageRecord, UsageSummary } from '@/types'
import { actionError, isDesktop, usageRevision, windowVisible } from './app'
import { shiftDay, startOfDay, type Summary } from './usage'

export interface UsageFilter {
  service: string; model: string; from: number; to: number; now: number
  afterFirst?: boolean
  anomaly?: Exclude<RecordFilter, 'all'>
  search: string; unknownModel: string; unknownProject: string
}
export interface RecordOrder { page: number; pageSize: number; sort: string; descending: boolean }
type Metadata = Pick<AppSnapshot['usage'], 'projectRoots' | 'sessionTitles'>
export interface UnpricedModel {
  reason: NonNullable<CostBreakdown['unpricedReason']>
  service: string
  model: string
  tokens: number | null
  count: number
}
export interface UsagePage {
  unpricedTokens: number
  total: Summary
  models: string[]
  groupCount: number
  performance: ModelPerformance[]
  counts: Record<RecordFilter, number> | null
  groups: { key: string; first: UsageRecord; total: Summary; last: number }[]
  records: UsageRecord[]
  metadata: Metadata
  context: { sessions: string[]; directories: string[]; tiers: Record<string, Summary> } | null
}
export interface UsageSession {
  records: UsageRecord[]
  metadata: Metadata
  localCodexThreads: string[]
  codexThreadParents: Record<string, string>
}
export interface OverviewData {
  previous: UsageSummary
  buckets: Record<number, {
    total: Summary; codex: UsageSummary; antigravity: UsageSummary
    models: { name: string; service: string; total: UsageSummary }[]
  }>
  activity: UsageSummary[]
  hasHistory: boolean
}
export interface UsageCosts { total: SessionCosts; buckets: SessionCosts[] }

// 每个页面只保留最后一次查询，包括尚未完成的请求。
const cache = new Map<string, { key: string; request: Promise<unknown> }>()
watch([windowVisible, usageRevision], () => cache.clear(), { flush: 'sync' })

export function cachedUsage<T>(command: string, args: Record<string, unknown>, name = command): Promise<T> {
  const key = JSON.stringify(args)
  const entry = cache.get(name)
  if (entry?.key === key) return entry.request as Promise<T>
  const request = invoke<T>(command, args)
  cache.set(name, { key, request })
  request.catch(() => { if (cache.get(name)?.request === request) cache.delete(name) })
  return request
}

export async function queryUsageOverview(filter: UsageFilter, starts: number[], previous: { from: number; to: number } | null) {
  const today = startOfDay(new Date(filter.now * 1000))
  const overview = await cachedUsage<OverviewData>('get_usage_overview', {
    filter, starts, previous: previous && [previous.from, previous.to],
    days: Array.from({ length: 371 }, (_, index) => shiftDay(today, index - 370).getTime() / 1000),
  })
  // 费用和趋势共用原始时间段下标，隐藏空日期前先对齐两份结果。
  const costs = Object.values(overview.buckets).some(bucket => bucket.total.priced)
    ? await cachedUsage<UsageCosts>('usage_cost_buckets', {
        service: filter.service === 'all' ? null : filter.service,
        model: filter.model === 'all' ? null : filter.model,
        from: filter.from,
        ends: starts.map((_, i) => Math.min(starts[i + 1] ?? filter.to, filter.to)),
      }).catch(() => null)
    : undefined
  return { overview, costs, previous: previous && { ...previous, total: overview.previous } }
}

export function useUsageQuery<T>(request: () => Promise<T> | null) {
  const result = shallowRef<T>()
  if (!isDesktop) return result
  watch([request, usageRevision], async ([pending], _, onCleanup) => {
    if (!pending) { result.value = undefined; return }
    let current = true
    onCleanup(() => { current = false })
    await pending.then(
      value => { if (current) result.value = value },
      error => { if (current) { result.value = undefined; actionError.value = String(error) } },
    )
  }, { immediate: true })
  return result
}

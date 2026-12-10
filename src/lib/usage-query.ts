import { shallowRef, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import type { AppSnapshot, UsageRecord, UsageSummary } from '@/types'
import { actionError, isDesktop, usageRevision, windowVisible } from './app'
import type { Summary } from './usage'

export interface UsageFilter {
  service: string; model: string; from: number; to: number; now: number
  search: string; unknownModel: string; unknownProject: string
}
export interface RecordOrder { page: number; pageSize: number; sort: string; descending: boolean }
type Metadata = Pick<AppSnapshot['usage'], 'projectRoots' | 'sessionTitles'>
export interface UsagePage {
  total: Summary
  models: string[]
  groupCount: number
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

export function useUsageQuery<T>(command: string, params: () => Record<string, unknown> | null, slot = () => command) {
  const result = shallowRef<T>()
  if (!isDesktop) return result
  watch([params, usageRevision], async ([args], _, onCleanup) => {
    if (!args) { result.value = undefined; return }
    let current = true
    onCleanup(() => { current = false })
    await cachedUsage<T>(command, args, slot()).then(
      value => { if (current) result.value = value },
      error => { if (current) { result.value = undefined; actionError.value = String(error) } },
    )
  }, { immediate: true })
  return result
}

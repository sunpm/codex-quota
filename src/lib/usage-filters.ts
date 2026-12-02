import { computed, ref, watch } from 'vue'
import { toRefs, useLocalStorage } from '@vueuse/core'
import { isPlainObject } from '@pmun/utils'
import type { Metric, Page, QuotaService, UsageService } from '@/types'
import type { SortDirection } from './table'
import { snapshot, usageSyncRows } from './app'
import { dateTimeKey, shiftDay, startOfDay, type UsageEntry } from './usage'

export const usageRanges = [{ value: 'today', label: '今天' }, { value: 'yesterday', label: '昨天' }, { value: '24h', label: '最近 24 小时' }, { value: '7', label: '7 天' }, { value: '30', label: '30 天' }, { value: 'all', label: '全部' }, { value: 'custom', label: '自定义' }] as const

export type UsageSort = Metric | 'last' | 'count' | 'hitRate'
interface UsageFilters {
  view: 'record' | 'session' | 'project'
  period: typeof usageRanges[number]['value']
  metric: Metric
  sort: UsageSort
  direction: SortDirection
  model: string
  search: string
  start: string
  end: string
}
type DetailPreferences = Pick<UsageFilters, 'view' | 'metric' | 'sort' | 'direction'>

export function parseUsageDateTime(value: string): number | null {
  if (!/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}(:[0-5]\d(\.\d{1,3})?)?$/.test(value)) return null
  const date = new Date(value)
  return Number.isFinite(date.getTime()) && dateTimeKey(date) === value.slice(0, 16) ? date.getTime() / 1000 : null
}

function readDetailPreferences(raw: string, defaults: DetailPreferences): DetailPreferences {
  const parsed: unknown = JSON.parse(raw)
  if (!isPlainObject(parsed)) return { ...defaults }
  const saved: Record<string, unknown> = parsed
  return {
    view: saved.view === 'project' || saved.view === 'record' ? saved.view : defaults.view,
    metric: saved.metric === 'cost' ? 'cost' : defaults.metric,
    sort: (['tokens', 'cost', 'last', 'count', 'hitRate'] as const).find(key => key === saved.sort) ?? (saved.metric === 'cost' ? 'cost' : defaults.sort),
    direction: saved.direction === 'asc' ? 'asc' : defaults.direction,
  }
}

function defaultFilters(): UsageFilters {
  const today = startOfDay(new Date())
  return { view: 'session', period: 'today', metric: 'tokens', sort: 'tokens', direction: 'desc', model: 'all', search: '', start: dateTimeKey(shiftDay(today, -6)), end: dateTimeKey(shiftDay(today, 1)) }
}

const initialDefaults = defaultFilters()
const defaultPreferences: DetailPreferences = {
  view: initialDefaults.view,
  metric: initialDefaults.metric,
  sort: initialDefaults.sort,
  direction: initialDefaults.direction,
}
// 仅持久化明细的视图和排序偏好，日期范围和筛选条件在每次启动时重置。
const detailPreferences = useLocalStorage('usage.filters.sessions.v1', { ...defaultPreferences }, {
  writeDefaults: false,
  serializer: { read: (raw: string) => readDetailPreferences(raw, defaultPreferences), write: JSON.stringify },
})
const details = ref<UsageFilters>({ ...initialDefaults, ...detailPreferences.value })
watch([() => details.value.view, () => details.value.metric, () => details.value.sort, () => details.value.direction], ([view, metric, sort, direction]) => {
  detailPreferences.value = { view, metric, sort, direction }
})
const overview = ref<UsageFilters>({ ...initialDefaults })
export const usageScope = ref<'all' | 'local'>('local')
const modelReturn = ref<{ filters: UsageFilters; service: UsageService | 'all' } | null>(null)
export const canRestoreModelFilters = computed(() => modelReturn.value !== null)

export function openModelSummary(filters: Partial<UsageFilters>, service = usageService.value) {
  modelReturn.value ??= { filters: { ...overview.value }, service: usageService.value }
  usageService.value = service
  overview.value = { ...overview.value, ...filters }
}
export function restoreModelFilters() {
  if (!modelReturn.value) return
  usageService.value = modelReturn.value.service
  overview.value = modelReturn.value.filters
  modelReturn.value = null
}
export function reconcileScopeFilters() {
  restoreModelFilters()
  const entries: UsageEntry[] = usageScope.value === 'all' ? usageSyncRows.value : snapshot.value.usage.records
  if (overview.value.model !== 'all' && !entries.some(record =>
    record.model === overview.value.model && (usageService.value === 'all' || usageService.value === record.service))) {
    overview.value.model = 'all'
  }
}
watch(usageScope, reconcileScopeFilters, { flush: 'sync' })
type ServiceFilter = UsageService | 'all'
export const usageService = useLocalStorage<ServiceFilter>('usage.service.v1', 'all', {
  serializer: { read: value => value === 'codex' || value === 'antigravity' ? value : 'all', write: value => value },
})
export function useUsageScope(page: () => Page) {
  const allDevices = computed(() => page() !== 'details' && snapshot.value.usageSync.enabled && usageScope.value === 'all')
  const sourceAvailable = computed(() => allDevices.value
    ? usageSyncRows.value.length > 0 || snapshot.value.usageSync.lastSuccessAt !== null
    : snapshot.value.usage.scannedAt !== null)
  const serviceEntries = computed(() => {
    const entries: UsageEntry[] = allDevices.value ? usageSyncRows.value : snapshot.value.usage.records
    return usageService.value === 'all' ? entries : entries.filter(row => row.service === usageService.value)
  })
  return { allDevices, sourceAvailable, serviceEntries }
}
export const quotaService = useLocalStorage<QuotaService>('quota.service.v1', 'all', {
  serializer: { read: value => value === 'codex' || value === 'antigravity' ? value : 'all', write: value => value },
})
// Apply the service reset before restoring the saved chart model.
watch(usageService, () => { details.value.model = 'all'; overview.value.model = 'all' }, { flush: 'sync' })
export const overviewGroupBy = ref<'model' | 'project' | 'session'>('model')
export const overviewTrendMetric = ref<Metric>('tokens')
export const chartReturn = ref<{
  page: 'overview' | 'quota'
  service: ServiceFilter
  filters: UsageFilters
} | null>(null)

export function syncOverviewToDetails(view: 'session' | 'project' = 'session') {
  chartReturn.value = null
  details.value = { ...overview.value, view, search: '' }
}

export function openChartRecords(from: number, to: number, source: 'overview' | 'quota' = 'overview') {
  chartReturn.value = { page: source, service: usageService.value, filters: { ...overview.value } }
  if (source === 'quota') usageService.value = 'codex'
  details.value = {
    ...overview.value,
    view: 'record', period: 'custom', model: source === 'overview' ? overview.value.model : 'all', search: '',
    start: dateTimeKey(new Date(from * 1000), true), end: dateTimeKey(new Date(to * 1000), true),
  }
}

export function restoreChartOverview() {
  if (!chartReturn.value) return
  usageService.value = chartReturn.value.service
  overview.value = { ...chartReturn.value.filters }
  chartReturn.value = null
}

export function useUsageFilters(page: () => Page) {
  const current = computed({
    get: () => page() === 'details' ? details.value : overview.value,
    set: (value: UsageFilters) => {
      if (page() === 'details') details.value = value
      else overview.value = value
    },
  })
  return toRefs(current)
}

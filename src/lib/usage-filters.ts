import { computed, ref, watch } from 'vue'
import { toRefs, useLocalStorage } from '@vueuse/core'
import { isPlainObject } from '@pmun/utils'
import type { Metric, Page, QuotaService, UsageService } from '@/types'
import type { SortDirection } from './table'
import { dateTimeKey, shiftDay, startOfDay } from './usage'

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

export function parseUsageDateTime(value: string, original?: number): number | null {
  // A local time occurs twice when clocks fall back. Keep the observed instant until edited.
  if (original !== undefined && value === dateTimeKey(new Date(original * 1000), true)) return original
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
type ServiceFilter = UsageService | 'all'
const storedService = useLocalStorage<ServiceFilter>('usage.service.v1', 'all', {
  serializer: { read: value => value === 'codex' || value === 'antigravity' ? value : 'all', write: value => value },
})
export const quotaService = useLocalStorage<QuotaService>('quota.service.v1', 'all', {
  serializer: { read: value => value === 'codex' || value === 'antigravity' ? value : 'all', write: value => value },
})
// Apply the service reset before restoring the saved chart model.
watch(storedService, () => { details.value.model = 'all'; overview.value.model = 'all' }, { flush: 'sync' })
export const overviewGroupBy = ref<'model' | 'project' | 'session'>('model')
export const overviewTrendMetric = ref<Metric>('tokens')
export const chartReturn = ref<{
  page: 'overview' | 'quota'
  service: ServiceFilter
  filters: UsageFilters
  cycle?: { from: number; to: number; service: ServiceFilter; details: UsageFilters }
} | null>(null)
export const usageService = computed({
  get: () => chartReturn.value?.cycle?.service ?? storedService.value,
  set: (service: ServiceFilter) => {
    const cycle = chartReturn.value?.cycle
    if (!cycle) storedService.value = service
    else if (cycle.service !== service) {
      cycle.service = service
      cycle.details.model = 'all'
    }
  },
})

export function syncOverviewToDetails(view: 'session' | 'project' = 'session') {
  chartReturn.value = null
  details.value = { ...overview.value, view, search: '' }
}

export function openChartRecords(from: number, to: number, source: 'overview' | 'quota' | 'quota-cycle' = 'overview') {
  const filters: UsageFilters = {
    ...(source === 'quota-cycle' ? details.value : overview.value),
    view: 'record', period: 'custom', model: source === 'overview' ? overview.value.model : 'all', search: '',
    start: dateTimeKey(new Date(from * 1000), true), end: dateTimeKey(new Date(to * 1000), true),
  }
  chartReturn.value = {
    page: source === 'overview' ? 'overview' : 'quota', service: usageService.value, filters: { ...overview.value },
    cycle: source === 'quota-cycle' ? { from, to, service: 'codex', details: filters } : undefined,
  }
  if (source === 'quota-cycle') return
  if (source === 'quota') usageService.value = 'codex'
  details.value = filters
}

export function restoreChartOverview() {
  if (!chartReturn.value) return
  if (!chartReturn.value.cycle) {
    usageService.value = chartReturn.value.service
    overview.value = { ...chartReturn.value.filters }
  }
  chartReturn.value = null
}

export function useUsageFilters(page: () => Page) {
  const current = computed({
    get: () => page() === 'details' ? chartReturn.value?.cycle?.details ?? details.value : overview.value,
    set: (value: UsageFilters) => {
      if (page() !== 'details') overview.value = value
      else if (chartReturn.value?.cycle) chartReturn.value.cycle.details = value
      else details.value = value
    },
  })
  return toRefs(current)
}

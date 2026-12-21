import { computed, ref, watch } from 'vue'
import { toRefs, useLocalStorage } from '@vueuse/core'
import { isPlainObject } from '@pmun/utils'
import { snapshot } from './app'
import { locale } from './i18n'
import type { Metric, Page, ServiceFilter, UsageService } from '@/types'
import type { ModelPerformance, RecordFilter } from './usage-performance'
import type { SortDirection } from './table'
import { dateTimeKey, shiftDay, startOfDay } from './usage'

export const usageRanges = [
  { value: 'today', label: '今天' },
  { value: 'yesterday', label: '昨天' },
  { value: '24h', label: '最近 24 小时' },
  { value: '7', label: '7 天' },
  { value: '30', label: '30 天' },
  { value: 'all', label: '全部' },
  { value: 'cycle5h', label: '本轮 5 小时', minutes: 300 },
  { value: 'cycle7d', label: '本轮 7 天', minutes: 10080 },
  { value: 'custom', label: '自定义' },
] as const

export type UsageSort = Metric | 'last' | 'count' | 'hitRate'

export function usageDateLabel(from: number, to: number) {
  // 结束时间不包含在区间内，午夜截止时只显示到前一天。
  const first = new Date(from * 1000), last = new Date(to * 1000 - 1)
  const year = first.getFullYear() === last.getFullYear() ? undefined : '2-digit'
  const format = new Intl.DateTimeFormat(locale.value, { year, month: 'numeric', day: 'numeric' })
  const start = format.format(first), end = format.format(last)
  return start === end ? start : `${start}–${end}`
}

interface UsageDateRange {
  period: typeof usageRanges[number]['value']
  customRange: { from: number; to: number }
}
interface UsageFilters {
  view: 'record' | 'session' | 'project'
  metric: Metric
  sort: UsageSort
  direction: SortDirection
  model: string
  search: string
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

const today = startOfDay(new Date())
const dateRange = ref<UsageDateRange>({
  period: 'today',
  customRange: { from: shiftDay(today, -6).getTime() / 1000, to: shiftDay(today, 1).getTime() / 1000 },
})
const defaultPreferences: DetailPreferences = { view: 'session', metric: 'tokens', sort: 'tokens', direction: 'desc' }
const initialDefaults: UsageFilters = { ...defaultPreferences, model: 'all', search: '' }
const detailPreferences = useLocalStorage('usage.filters.sessions.v1', { ...defaultPreferences }, {
  writeDefaults: false,
  serializer: { read: (raw: string) => readDetailPreferences(raw, defaultPreferences), write: JSON.stringify },
})
const details = ref<UsageFilters>({ ...initialDefaults, ...detailPreferences.value })
watch([() => details.value.view, () => details.value.metric, () => details.value.sort, () => details.value.direction], ([view, metric, sort, direction]) => {
  detailPreferences.value = { view, metric, sort, direction }
})
const overview = ref<UsageFilters>({ ...initialDefaults })
function readServiceFilter(value: string): ServiceFilter {
  return value === 'codex' || value === 'antigravity' ? value : 'all'
}
export const preferredService = useLocalStorage<ServiceFilter>('usage.service.v1', 'all', {
  serializer: { read: readServiceFilter, write: value => value },
})
// 旧版默认打开额度页，两边各选了具体服务时沿用额度页的选择。
const legacyQuotaService = localStorage.getItem('quota.service.v1')
if (legacyQuotaService !== null) {
  const service = readServiceFilter(legacyQuotaService)
  if (service !== 'all') preferredService.value = service
  localStorage.removeItem('quota.service.v1')
}
const services = ['codex', 'antigravity'] as const
export const monitoredServices = computed(() => {
  const { monitoringEnabled, antigravityEnabled } = snapshot.value.settings
  return services.filter(service => service === 'codex' ? monitoringEnabled : antigravityEnabled)
})
export const usageServices = computed(() => {
  const usage = snapshot.value.usage
  return services.filter(service => monitoredServices.value.includes(service)
    || (usage.services?.includes(service) ?? usage.records.some(record => record.service === service)))
})

export function serviceFor(available: UsageService[]): ServiceFilter {
  if (available.length === 0) return 'all'
  return available.length === 1 ? available[0] : preferredService.value
}
export const selectedService = computed(() => serviceFor(usageServices.value))

export const overviewGroupBy = ref<'model' | 'project' | 'session' | 'performance'>('model')
export const overviewTrendGroup = ref<'service' | 'category'>('service')
export const overviewHitRate = ref(true)
export const overviewTrendMetric = ref<Metric>('tokens')
export const performanceSort = ref<keyof Omit<ModelPerformance, 'service' | 'model' | 'firstSamples'>>('speed')
export const performanceDirection = ref<SortDirection>('desc')
export const afterFirst = ref(false)
export const recordFilter = ref<RecordFilter>('all')
export const chartReturn = ref<{
  performance?: boolean
  page: 'overview' | 'quota'
  service: ServiceFilter
  dateRange: UsageDateRange
  filters: UsageFilters
} | null>(null)

watch(selectedService, () => {
  details.value.model = 'all'
  overview.value.model = 'all'
}, { flush: 'sync' })

export function syncOverviewToDetails(view: UsageFilters['view'] = 'session') {
  recordFilter.value = 'all'
  chartReturn.value = null
  details.value = { ...overview.value, view, search: '' }
}

export function openPerformanceRecords(row?: ModelPerformance, slow = false) {
  chartReturn.value = { page: 'overview', performance: true, service: preferredService.value, dateRange: { ...dateRange.value }, filters: { ...overview.value } }
  if (row) preferredService.value = row.service
  details.value = { ...chartReturn.value.filters, view: 'record', model: row?.model ?? overview.value.model, search: '' }
  recordFilter.value = slow ? 'slowFirst' : 'all'
}

export function openChartRecords(from: number, to: number, source: 'overview' | 'quota' = 'overview') {
  recordFilter.value = 'all'
  chartReturn.value = { page: source, service: preferredService.value, dateRange: dateRange.value, filters: { ...overview.value } }
  if (source === 'quota') preferredService.value = 'codex'
  dateRange.value = { period: 'custom', customRange: { from, to } }
  details.value = { ...overview.value, view: 'record', model: source === 'overview' ? overview.value.model : 'all', search: '' }
}

export function restoreChartOverview() {
  const origin = chartReturn.value
  if (!origin) return
  preferredService.value = origin.service
  dateRange.value = origin.dateRange
  overview.value = origin.filters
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
  return { ...toRefs(current), ...toRefs(dateRange) }
}

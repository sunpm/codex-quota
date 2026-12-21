<script setup lang="ts">
import { locale, t } from '@/lib/i18n'
import { computed, defineAsyncComponent, ref, watch } from 'vue'
import { ChevronLeft, ChevronRight, CircleHelp, Database, Download, ListOrdered, Search, Share } from '@lucide/vue'
import { TooltipProvider, TooltipRoot, TooltipTrigger, TooltipPortal, TooltipContent } from 'reka-ui'
import type { AppSnapshot, Metric, Page, UsageRecord } from '@/types'
import { basename, costCardTitle, costColumnLabel, costLabel, costTooltip, dateText, metricShare, modelName, percent, serviceName, shiftDay, startOfDay, summarize, summaryMoney, tokenCount, type Summary } from '@/lib/usage'
import PerformanceTable from './PerformanceTable.vue'
import { filters, previewMatches, previewPerformance, previewSpeed, type ModelPerformance } from '@/lib/usage-performance'
import { afterFirst, recordFilter, openPerformanceRecords, chartReturn, openChartRecords, overviewGroupBy, syncOverviewToDetails, selectedService, usageRanges, useUsageFilters, type UsageSort } from '@/lib/usage-filters'
import { cachedUsage, queryUsageOverview, useUsageQuery, type UsagePage, type UsageSession, type UsageFilter, type RecordOrder } from '@/lib/usage-query'
import { isDesktop, isPreview, systemCommand } from '@/lib/app'
import { usageRecordsCsv } from '@/lib/usage-csv'
import { privateProject, privateSession } from '@/lib/privacy'
import { compareTableNumbers, useTablePage } from '@/lib/table'
import TablePagination from './TablePagination.vue'
import TableSortButton from './TableSortButton.vue'
import TableHeaderHelp from './TableHeaderHelp.vue'
import UsageRecordTable from './UsageRecordTable.vue'
import DetailColumnsMenu from './DetailColumnsMenu.vue'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import UsageActivity from './UsageActivity.vue'
import UnpricedUsage from './UnpricedUsage.vue'
import UsageOverview from './UsageOverview.vue'
import UsageDateRangeMenu from './UsageDateRangeMenu.vue'
import SlidingSelection from './SlidingSelection.vue'
import UsageDetailDialog from './UsageDetailDialog.vue'
import antigravityIcon from '@/assets/antigravity.svg?url'

const UsageShareDialog = defineAsyncComponent(() => import('./UsageShareDialog.vue'))
const sharing = ref(false)
const props = defineProps<{ state: AppSnapshot; page: Page; clock: { current: number; now: number; calendar: string } }>()
const emit = defineEmits<{ navigate: [page: Page, returnToChart?: boolean]; ready: []; showRange: [from: number, to: number] }>()
const { view, period, metric, sort, direction, model, search: searchInput, customRange } = useUsageFilters(() => props.page)
const search = ref(searchInput.value)
watch([searchInput, () => props.page], ([text, page], [, previousPage], onCleanup) => {
  if (!text.trim() || page !== previousPage) {
    search.value = text
    return
  }
  const timer = setTimeout(() => { search.value = text }, 250)
  onCleanup(() => clearTimeout(timer))
})
const groupBy = overviewGroupBy
const overview = computed(() => props.page === 'overview')
const chartReturnLabel = computed(() => chartReturn.value?.performance ? t('返回排行') : chartReturn.value?.page === 'quota' ? t('返回额度趋势') : t('返回图表'))
const now = computed(() => props.clock.now)
const sourceRecords = computed(() => props.state.usage.records)
const requestedGroup = computed(() => props.page === 'details' ? view.value : groupBy.value)
const detailKey = ref<string | null>(null)
const tableScroll = ref<HTMLElement | null>(null)
watch([() => props.page, requestedGroup, selectedService], () => { detailKey.value = null })
watch(requestedGroup, value => { if (value !== 'session' && sort.value === 'last') { sort.value = metric.value; direction.value = 'desc' } }, { immediate: true })
const cycles = computed(() => {
  const result = new Map<string, { from: number; duration: number }>()
  if (selectedService.value !== 'codex' || !props.state.settings.monitoringEnabled) return result
  for (const item of usageRanges) {
    if (!('minutes' in item)) continue
    const reset = props.state.quota.windows.find(w => w.bucket === 'codex' && w.durationMinutes === item.minutes)?.resetsAt
    const duration = item.minutes * 60
    if (reset && reset > props.clock.current && reset - duration <= props.clock.current) {
      result.set(item.value, { from: reset - duration, duration })
    }
  }
  return result
})
const ranges = computed(() => usageRanges.filter(item => !('minutes' in item) || cycles.value.has(item.value)))
const cycle = computed(() => cycles.value.get(period.value))
watch([period, cycle], () => {
  if (period.value.startsWith('cycle') && !cycle.value) period.value = 'today'
}, { immediate: true })
const range = computed(() => {
  const today = startOfDay(new Date(now.value * 1000))
  // The charts and the native cost query share the same exclusive upper bound.
  const cutoff = (Math.floor(now.value * 1000) + 1) / 1000
  if (cycle.value) return { from: cycle.value.from, to: Math.max(cutoff, cycle.value.from), days: 0 }
  if (period.value === 'all') return { from: 0, to: cutoff, days: 0 }
  if (period.value === '24h') return { from: now.value - 86400, to: now.value, days: 0 }
  if (period.value === 'custom') {
    return { from: customRange.value.from, to: Math.min(customRange.value.to, cutoff), days: 0 }
  }
  let from = today, to = shiftDay(today, 1)
  if (period.value === 'yesterday') { from = shiftDay(today, -1); to = today }
  else if (period.value === '7' || period.value === '30') from = shiftDay(today, 1 - Number(period.value))
  const days = Math.round((Date.UTC(to.getFullYear(), to.getMonth(), to.getDate()) - Date.UTC(from.getFullYear(), from.getMonth(), from.getDate())) / 86400000)
  return { from: from.getTime() / 1000, to: Math.min(to.getTime() / 1000, cutoff), days }
})
const availableRecords = computed(() => sourceRecords.value.filter(record => (selectedService.value === 'all' || record.service === selectedService.value) && record.date <= now.value))
const canQuery = computed(() => props.state.usage.scannedAt !== null)
const models = computed(() => {
  const names = new Set(nativeResult.value?.filter.service === selectedService.value ? nativeResult.value.page.models : undefined)
  for (const record of availableRecords.value) names.add(record.model)
  if (model.value !== 'all') names.add(model.value)
  return [...names].sort()
})
const inModel = (record: UsageRecord) => model.value === 'all' || record.model === model.value
const records = computed(() => {
  if (isDesktop) return sourceRecords.value
  const { from, to } = range.value
  return availableRecords.value.filter(record => record.date >= from && record.date < to && inModel(record))
})
const total = computed(() => nativePage.value?.total ?? summarize(records.value))
const unpricedTokens = computed(() => nativePage.value?.unpricedTokens
  ?? records.value.reduce((sum, row) => row.cost === null ? sum + tokenCount(row) : sum, 0))
const annualRecords = computed(() => isDesktop || model.value === 'all' ? availableRecords.value : availableRecords.value.filter(inModel))
const previousRange = computed(() => {
  if (period.value === 'all' || range.value.to <= range.value.from) return null
  const duration = period.value === 'custom' ? customRange.value.to - customRange.value.from : cycle.value?.duration ?? 86400
  const from = range.value.days ? shiftDay(new Date(range.value.from * 1000), -range.value.days).getTime() / 1000 : range.value.from - duration
  const to = range.value.days ? shiftDay(new Date(range.value.to * 1000), -range.value.days).getTime() / 1000 : range.value.to - duration
  return { from, to }
})
const byHour = computed(() => period.value === 'cycle5h' || period.value === 'today' || period.value === 'yesterday' || period.value === '24h' || period.value === 'custom' && customRange.value.to - customRange.value.from <= 86400)
const recordView = computed(() => props.page === 'details' && view.value === 'record')
const performanceRows = computed(() => nativePage.value?.performance ?? previewPerformance(records.value, afterFirst.value))
const highlightedColumn = computed(() => filters.find(item => item.key === recordFilter.value)?.column)
const { page: tablePage, pageSize } = useTablePage('usage.summary.pageSize.v1')
const recordOrder = ref<RecordOrder>()
const filter = computed<UsageFilter>(() => ({
  service: selectedService.value, model: model.value, from: range.value.from, to: range.value.to, now: now.value,
  search: overview.value ? '' : search.value.trim().toLowerCase(),
  afterFirst: recordView.value || requestedGroup.value === 'performance' ? afterFirst.value : undefined,
  anomaly: recordView.value && recordFilter.value !== 'all' ? recordFilter.value : undefined,
  unknownModel: t('未知模型'), unknownProject: t('未知项目'),
}))
const starts = computed(() => {
  const times: number[] = []
  if (!overview.value) return times
  const { from, to } = range.value
  const first = new Date(from * 1000)
  if (byHour.value) {
    first.setMinutes(0, 0, 0)
    const end = period.value === 'today' || period.value === 'yesterday' ? shiftDay(startOfDay(first), 1).getTime() / 1000 : to
    for (let hour = first.getTime() / 1000; hour < end; hour += 3600) times.push(hour)
  } else {
    const earliest = props.state.usage.firstRecordAt ?? records.value.reduce((min, row) => Math.min(min, row.date), to)
    const start = period.value === 'all' || to - from > 366 * 86400 ? Math.max(from, earliest) : from
    for (let day = startOfDay(new Date(start * 1000)); day.getTime() / 1000 < to; day = shiftDay(day, 1)) times.push(day.getTime() / 1000)
  }
  return times
})
const filterKey = computed(() => JSON.stringify([selectedService.value, period.value, cycle.value?.from, model.value, customRange.value, search.value, filter.value.anomaly, filter.value.afterFirst]))
const chartParams = computed(() => ({
  starts: starts.value, range: range.value, period: period.value, byHour: byHour.value,
  service: selectedService.value, model: model.value, now: now.value,
}))
const nativeResult = useUsageQuery(() => {
  if (!canQuery.value) return null
  const order = recordView.value ? recordOrder.value : {
    page: tablePage.value, pageSize: pageSize.value, sort: sort.value, descending: direction.value === 'desc',
  }
  if (!order) return null
  const key = filterKey.value
  const query = { filter: filter.value, group: requestedGroup.value, ...order }
  const page = cachedUsage<UsagePage>('get_usage_page', { query }, props.page)
  // 时间轴、图例和统计结果一起切换，避免把上一份数据画在新坐标上。
  const chart = overview.value ? chartParams.value : undefined
  const stats = chart && queryUsageOverview(query.filter, chart.starts, previousRange.value)
  return Promise.all([page, stats]).then(([page, stats]) => ({ page, stats, chart, key, filter: query.filter, group: query.group }))
})
const grouping = computed(() => nativeResult.value?.group ?? requestedGroup.value)
const performanceView = computed(() => grouping.value === 'performance')
const nativePage = computed(() => nativeResult.value?.page)
const nativeOverview = computed(() => nativeResult.value?.stats?.overview)
const chart = computed(() => nativeResult.value?.chart ?? chartParams.value)
const tableState = computed(() => nativePage.value
  ? { ...props.state, usage: { ...props.state.usage, ...nativePage.value.metadata } } : props.state)
const projectRoots = computed(() => tableState.value.usage.projectRoots)
const sessionTitles = computed(() => tableState.value.usage.sessionTitles)
const hasUsageResult = computed(() => canQuery.value && (!isDesktop || !!nativePage.value))
const pending = computed(() => isDesktop && canQuery.value && !nativeResult.value)
const switching = computed(() => !!nativeResult.value && (nativeResult.value.key !== filterKey.value || nativeResult.value.group !== requestedGroup.value))
watch(pending, busy => { if (!busy) emit('ready') }, { flush: 'post' })
watch([view, () => props.page, search], () => { nativeResult.value = undefined })
const previous = computed(() => {
  if (nativeResult.value?.stats) return nativeResult.value.stats.previous
  if (!previousRange.value) return null
  const { from, to } = previousRange.value
  return { from, to, total: summarize(availableRecords.value.filter(record => record.date >= from && record.date < to && inModel(record))) }
})

function grouped(kind: string) {
  const values = new Map<string, UsageRecord[]>()
  for (const record of records.value) {
    const value = kind === 'session' ? record.session : kind === 'project' ? projectRoots.value[record.project] ?? record.project : record.model
    const key = `${record.service}:${value}`
    const bucket = values.get(key) ?? []; bucket.push(record); values.set(key, bucket)
  }
  const rows = nativePage.value?.groups.map(group => ({ ...group, records: [] as UsageRecord[] }))
    ?? [...values].map(([key, records]) => ({ key, records, first: records[0]!, total: summarize(records), last: records.reduce((latest, record) => Math.max(latest, record.date), 0) }))
  return rows.map(group => {
    const { first } = group
    const project = projectRoots.value[first.project] ?? first.project
    const sessionTitle = kind === 'session' && first.service === 'codex' ? sessionTitles.value[first.session] : undefined
    const name = kind === 'session' ? sessionTitle || basename(project) : kind === 'project' ? basename(project) : modelName(first.model)
    const subtitle = kind === 'session' ? `${serviceName(first.service)}${sessionTitle ? ` · ${basename(project)}` : ''} · ${first.session.slice(0, 12)}`
      : kind === 'project' ? `${serviceName(first.service)} · ${project || t('未知目录')}` : serviceName(first.service)
    return { ...group, project, name, subtitle }
  })
}
const groups = computed(() => {
  if (recordView.value) return []
  const query = props.page === 'details' ? search.value.trim().toLowerCase() : ''
  const rows = grouped(grouping.value)
  if (isDesktop) return rows
  const matching = query ? rows.filter(group => `${group.name} ${group.key} ${group.project}`.toLowerCase().includes(query)) : rows
  return matching.sort((a, b) => {
    const key = sort.value
    const aValue = key === 'last' ? a.last : key === 'cost' ? (a.total.priced ? Number(a.total.amount) : null) : a.total[key]
    const bValue = key === 'last' ? b.last : key === 'cost' ? (b.total.priced ? Number(b.total.amount) : null) : b.total[key]
    return compareTableNumbers(aValue, bValue, direction.value) || a.key.localeCompare(b.key)
  })
})
const groupCount = computed(() => performanceView.value ? performanceRows.value.length : nativePage.value?.groupCount ?? groups.value.length)
const pageRows = computed(() => isDesktop ? groups.value : groups.value.slice((tablePage.value - 1) * pageSize.value, tablePage.value * pageSize.value))
watch(groupCount, count => { tablePage.value = Math.min(tablePage.value, Math.max(1, Math.ceil(count / pageSize.value))) })
watch([() => props.page, requestedGroup, selectedService, period, model, search, customRange, sort, direction], () => { tablePage.value = 1 })
watch([tablePage, pageSize, requestedGroup, selectedService, period, model, search, customRange, sort, direction], () => { tableScroll.value?.scrollTo(0, 0) }, { flush: 'post' })
function selectSort(key: UsageSort) {
  direction.value = sort.value === key && direction.value === 'desc' ? 'asc' : 'desc'
  sort.value = key
  if (key === 'tokens' || key === 'cost') metric.value = key
}
const sortState = (key: UsageSort) => sort.value === key ? direction.value === 'asc' ? 'ascending' : 'descending' : 'none'
const searchedRecords = computed(() => {
  const query = search.value.trim().toLowerCase()
  if (!query) return records.value
  return records.value.filter(record => `${record.service === 'codex' ? sessionTitles.value[record.session] ?? '' : ''} ${record.service} ${serviceName(record.service)} ${record.session} ${record.id} ${record.project} ${projectRoots.value[record.project] ?? ''} ${record.model} ${modelName(record.model)}`.toLowerCase().includes(query))
})
const measuredRecords = computed(() => searchedRecords.value.map(r => ({ ...r, speed: previewSpeed(r, afterFirst.value) })))
const matchingRecords = computed(() => isDesktop ? nativePage.value?.records ?? []
  : measuredRecords.value.filter(r => previewMatches(r, recordFilter.value, afterFirst.value)))
const quickFilters = computed(() => filters.map(item => ({
  ...item, count: isDesktop ? nativePage.value?.counts?.[item.key]
    : measuredRecords.value.filter(r => previewMatches(r, item.key, afterFirst.value)).length,
})))
const summaryTotal = computed(() => {
  if (isDesktop) return total.value
  if (recordView.value) return summarize(matchingRecords.value)
  return !overview.value && search.value.trim() ? summarize(groups.value.flatMap(group => group.records)) : total.value
})
function pricingCoverage(summary: Summary) {
  return summary.count ? t('已计价 {priced}/{count} 条', { priced: summary.priced.toLocaleString(locale.value), count: summary.count.toLocaleString(locale.value) }) : t('无记录')
}
const shareMetrics = computed<Metric[]>(() => grouping.value === 'model' ? ['tokens', 'cost'] : [metric.value])
function displayGroup(group: ReturnType<typeof grouped>[number]) {
  if (!props.state.settings.privacyMode || grouping.value === 'model') return group
  const record = group.first
  const project = privateProject(record, projectRoots.value)
  const service = serviceName(record.service)
  return grouping.value === 'session'
    ? { ...group, name: privateSession(record.service, record.session), subtitle: `${service} · ${project}` }
    : { ...group, name: project, subtitle: service }
}
const summaryRows = computed(() => pageRows.value.map(group => ({
  ...displayGroup(group), shares: [
    ...shareMetrics.value.map(metric => ({ metric, value: metricShare(group.total, summaryTotal.value, metric) })),
    { metric: 'hitRate', value: group.total.hitRate },
  ],
})))
const session = useUsageQuery(() => detailKey.value && grouping.value === 'session'
  ? cachedUsage<UsageSession>('get_usage_session', { key: detailKey.value, filter: filter.value }) : null)
watch([detailKey, period, customRange, model, selectedService], () => { session.value = undefined })
const detail = computed(() => {
  const group = detailKey.value && groups.value.find(group => group.key === detailKey.value)
  if (!group) return null
  const { name } = displayGroup(group)
  if (grouping.value !== 'session') return { name, records: group.records, state: tableState.value }
  if (!isDesktop) return { name, records: group.records, scope: records.value, state: props.state }
  if (!session.value) return null
  const { records: scope, metadata, codexThreadParents, localCodexThreads } = session.value
  const root = scope.filter(record => record.session === group.first.session)
  if (!root.length) return null
  return { name, records: root, scope, state: { ...props.state, usage: { ...props.state.usage, ...metadata, codexThreadParents, localCodexThreads } } }
})
const exporting = ref(false)
async function exportRecords() {
  if (isPreview) {
    const contents = usageRecordsCsv(matchingRecords.value, afterFirst.value)
    const link = document.createElement('a')
    link.href = URL.createObjectURL(new Blob([contents], { type: 'text/csv;charset=utf-8' }))
    link.download = 'codex-quota-usage.csv'
    link.click()
    setTimeout(() => URL.revokeObjectURL(link.href), 0)
    return
  }
  exporting.value = true
  await systemCommand('save_usage_csv', { filter: filter.value })
  exporting.value = false
}
function showPerformanceRecords(row?: ModelPerformance, slow = false) {
  openPerformanceRecords(row, slow)
  emit('navigate', 'details')
}
function openInDetails(targetView: 'record' | 'session' | 'project') { syncOverviewToDetails(targetView); emit('navigate', 'details') }
function openTimeRecords(from: number, to: number) {
  openChartRecords(from, to)
  emit('navigate', 'details')
}
</script>

<template>
  <div class="usage-page" :aria-busy="pending || switching" :inert="switching" :class="{ 'table-page': page !== 'overview' }">
    <Teleport defer to="#page-tools">
      <div class="usage-header-tools">
        <UsageDateRangeMenu v-model="period" v-model:custom-range="customRange" :range :ranges />
        <label class="sr-only" for="model-filter">{{ t('模型') }}</label>
        <NativeSelect id="model-filter" :model-value="model" :title="model === 'all' ? t('全部模型') : modelName(model)" @change="model = ($event.target as HTMLSelectElement).value"><NativeSelectOption value="all">{{ t('全部模型') }}</NativeSelectOption><NativeSelectOption v-for="item in models" :key="item" :value="item">{{ modelName(item) }}</NativeSelectOption></NativeSelect>
        <Button v-if="overview" class="share-trigger" size="sm" variant="outline" :title="t('分享用量')" :disabled="pending || switching || !total.count" @click="sharing = true"><Share /><span>{{ t('分享') }}</span></Button>
        <div class="source-label">
          <span class="scope-text" :title="state.settings.privacyMode ? undefined : state.usage.source">{{ t('本机日志') }}</span>
          <TooltipProvider :delay-duration="200"><TooltipRoot>
            <TooltipTrigger as-child><Button variant="ghost" size="icon-xs" class="source-info-trigger" :aria-label="t('统计范围说明')"><CircleHelp :size="12" /></Button></TooltipTrigger>
            <TooltipPortal><TooltipContent class="source-info-tooltip" side="bottom" align="start" :side-offset="6">{{ t('包含本机已采集历史，可能来自多个账号；不代表当前账号或其他设备的全部用量。时间按本地时区计算，包含开始、不包含结束。') }}</TooltipContent></TooltipPortal>
          </TooltipRoot></TooltipProvider>
        </div>
        <Button v-if="page === 'details' && chartReturn" variant="ghost" size="sm" class="usage-chart-back" :title="chartReturnLabel" @click="emit('navigate', chartReturn.page, true)"><ChevronLeft :size="13" /><span>{{ chartReturnLabel }}</span></Button>
      </div>
    </Teleport>
    <div v-if="hasUsageResult && summaryTotal.incomplete" class="notice warning">{{ t('部分记录缺少 Token 计数，汇总仅包含已知用量。') }}</div>
    <template v-if="overview">
      <section v-if="!pending && (!hasUsageResult || !total.count)" class="surface no-usage">
        <Database :size="22" />
        <h2>{{ state.usage.scannedAt === null ? t('尚未读取本机日志') : t('此时间范围没有用量记录') }}</h2>
      </section>
      <UsageOverview v-else-if="total.count" v-bind="chart" :native="nativeOverview" :costs="nativeResult?.stats?.costs" :records :total :previous :unpriced-tokens :animations="state.settings.animations" @select="openTimeRecords">
        <template v-if="sharing" #share="{ buckets, costs }">
          <UsageShareDialog :filter="nativeResult?.filter ?? filter" :total :costs :unpriced-tokens :buckets :by-hour="chart.byHour" :records :grouped :animations="state.settings.animations" @close="sharing = false" />
        </template>
        <UnpricedUsage :key="nativeResult?.key ?? filterKey" :filter="nativeResult?.filter ?? filter" :records :total :unpriced-tokens :state />
      </UsageOverview>
    </template>
    <dl v-else class="surface summary-bar">
      <div><dt>{{ summaryTotal.incomplete ? t('已知用量') : t('总 Tokens') }}</dt><dd>{{ hasUsageResult ? summaryTotal.tokens.toLocaleString(locale) : '—' }}</dd></div>
      <div :title="costCardTitle(summaryTotal) + ' · ' + pricingCoverage(summaryTotal)">
        <dt>{{ costLabel(summaryTotal) }}</dt>
        <dd :class="{ 'unpriced-text': summaryTotal.unpriced }">{{ hasUsageResult ? summaryMoney(summaryTotal) : '—' }}</dd>
      </div>
      <div :title="t('缓存命中 ÷ 全部输入')"><dt>{{ t('缓存命中率') }}</dt><dd>{{ hasUsageResult ? percent(summaryTotal.hitRate) : '—' }}</dd></div>
      <div><dt>{{ t('对话数') }}</dt><dd>{{ hasUsageResult ? summaryTotal.sessions.toLocaleString(locale) : '—' }}</dd></div>
      <div><dt>{{ t('记录数') }}</dt><dd>{{ hasUsageResult ? summaryTotal.count.toLocaleString(locale) : '—' }}</dd></div>
    </dl>
    <section v-show="!overview || (!pending && hasUsageResult && total.count)" class="surface table-surface" :class="{ 'overview-table': overview }">
      <div class="section-heading">
        <template v-if="page === 'overview'">
          <div class="summary-table-heading">
            <h2><ListOrdered />{{ t('排行') }}</h2>
            <SlidingSelection v-slot="{ highlight }" :selection="groupBy" class="segmented" role="group" :aria-label="t('汇总分组')">
              <component :is="highlight ? 'span' : 'label'" v-for="item in [{ value: 'model', label: t('模型') }, { value: 'project', label: t('项目') }, { value: 'session', label: t('对话') }, { value: 'performance', label: t('性能') }]" :key="item.value" class="segment-option" :data-selected="groupBy === item.value"><input v-if="!highlight" v-model="groupBy" class="sr-only" type="radio" name="overview-group" :value="item.value" />{{ item.label }}</component>
            </SlidingSelection>
            <span class="count">{{ hasUsageResult ? t('{count} 项', { count: groupCount.toLocaleString(locale) }) : '—' }}</span>
          </div>
        </template>
        <template v-else>
          <SlidingSelection v-slot="{ highlight }" :selection="view" class="segmented" role="group" :aria-label="t('明细分组')">
            <component :is="highlight ? 'span' : 'label'" v-for="item in [{ value: 'record', label: t('按记录') }, { value: 'session', label: t('按对话') }, { value: 'project', label: t('按项目') }]" :key="item.value" class="segment-option" :data-selected="view === item.value"><input v-if="!highlight" v-model="view" class="sr-only" type="radio" name="detail-view" :value="item.value" @change="searchInput = ''; recordFilter = 'all'" />{{ item.label }}</component>
          </SlidingSelection>
          <div class="record-actions">
            <label class="search-box">
              <Search :size="14" />
              <Input v-model="searchInput" data-size="sm" :type="state.settings.privacyMode ? 'password' : 'text'" autocomplete="off" :placeholder="locale === 'en' ? t('搜索') : view === 'record' ? t('搜索对话、项目或模型') : view === 'session' ? t('搜索对话或项目') : t('搜索项目')" :aria-label="t('搜索')" />
            </label>
            <template v-if="recordView">
              <DetailColumnsMenu :selected="state.settings.detailColumns" />
              <Button variant="outline" size="sm" :disabled="exporting || searchInput !== search || !matchingRecords.length" :aria-label="t('导出 CSV…')" :title="t('导出 CSV…')" @click="exportRecords"><Download />CSV</Button>
            </template>
          </div>
        </template>
        <div v-if="overview || recordView" class="flex items-center gap-1">
          <template v-if="performanceView || recordView">
            <SlidingSelection v-slot="{ highlight }" :selection="Number(afterFirst)" class="segmented" role="group" :aria-label="t('测速口径')">
              <component :is="highlight ? 'span' : 'label'" v-for="value in [false, true]" :key="String(value)" class="segment-option" :data-selected="afterFirst === value">
                <input v-if="!highlight" v-model="afterFirst" type="radio" name="speed-basis" class="sr-only" :value />
                {{ t(value ? '首字后' : '端到端') }}
              </component>
            </SlidingSelection>
            <TableHeaderHelp metric="basis" :after-first />
          </template>
          <Button v-if="overview" variant="ghost" size="sm" @click="groupBy === 'performance' ? showPerformanceRecords() : openInDetails(groupBy === 'model' ? 'record' : groupBy)">{{ t('在明细中查看') }}<ChevronRight :size="13" /></Button>
        </div>
      </div>
      <div v-if="recordView" class="quick-filters" role="group" :aria-label="t('按记录')">
        <Button v-for="item in quickFilters" :key="item.key" variant="ghost" size="sm" :aria-pressed="recordFilter === item.key" @click="recordFilter = item.key">
          {{ t(item.label) }} <span class="tabular-nums">{{ item.count?.toLocaleString(locale) ?? '—' }}</span>
        </Button>
      </div>
      <UsageRecordTable v-if="recordView" :highlight="highlightedColumn" :after-first v-show="!pending" :records="matchingRecords" :state="tableState" :remote-total="isDesktop ? nativePage?.total.count ?? 0 : undefined" @order="recordOrder = $event" :reset-key="filterKey" show-identity />
      <PerformanceTable v-else-if="performanceView" :rows="performanceRows" :reset-key="filterKey" @open="showPerformanceRecords" />
      <template v-else><div v-show="!pending" ref="tableScroll" class="table-scroll"><table class="usage-table" :class="{ 'project-table': grouping === 'project' }">
        <thead><tr>
          <th class="name-column">{{ grouping === 'session' ? t('对话') : grouping === 'project' ? t('项目') : t('模型') }}</th>
          <th class="number tokens-column" :aria-sort="sortState('tokens')"><TableSortButton label="Tokens" :active="sort === 'tokens'" :direction="direction" @click="selectSort('tokens')" /></th>
          <th class="number cost-column" :aria-sort="sortState('cost')"><TableSortButton :label="locale === 'en' ? 'Est. cost' : costColumnLabel(summaryTotal)" :active="sort === 'cost'" :direction="direction" @click="selectSort('cost')" /></th>
          <th class="number count-column" :aria-sort="sortState('count')"><TableSortButton :label="locale === 'en' ? 'Count' : t('记录数')" :active="sort === 'count'" :direction="direction" @click="selectSort('count')" /></th>
          <th v-for="shareMetric in shareMetrics" :key="shareMetric" class="number share-column">{{ shareMetric === 'tokens' ? t('Tokens 占比') : t('费用占比') }}</th>
          <th class="number cache-column" :aria-sort="sortState('hitRate')">
            <TableHeaderHelp metric="hitRate">
              <TableSortButton title="" :label="locale === 'en' ? 'Hit rate' : t('缓存命中率')" :active="sort === 'hitRate'" :direction="direction" @click="selectSort('hitRate')" />
            </TableHeaderHelp>
          </th>
          <th v-if="grouping !== 'model'" class="secondary-column" :class="{ 'time-column': grouping === 'session' }" :aria-sort="grouping === 'session' ? sortState('last') : undefined"><TableSortButton v-if="grouping === 'session'" :label="t('最近用量')" :active="sort === 'last'" :direction="direction" @click="selectSort('last')" /><template v-else>{{ state.settings.privacyMode ? t('服务') : t('目录') }}</template></th>
        </tr></thead>
        <tbody><tr v-for="group in summaryRows" :key="group.key" :class="{ chosen: detailKey === group.key }" @click="detailKey = group.key">
          <td>
            <button class="table-link" :title="state.settings.privacyMode ? group.name : `${group.name}\n${group.key}`" @click.stop="detailKey = group.key">
              <span v-if="group.first.service === 'codex'" class="service-icon codex-icon" aria-label="Codex" />
              <img v-else class="service-icon" :src="antigravityIcon" alt="Antigravity" />
              <span>{{ group.name }}<small v-if="grouping === 'session'">{{ group.subtitle }}</small></span>
              <ChevronRight :size="13" />
            </button>
          </td>
          <td class="number" :title="group.total.tokens.toLocaleString(locale)">{{ group.total.tokens.toLocaleString(locale) }}</td>
          <td class="number" :title="group.total.unpriced ? `${costTooltip(group.total)} · ${pricingCoverage(group.total)}` : costTooltip(group.total)"><span :class="{ 'unpriced-text': group.total.count && !group.total.priced }">{{ summaryMoney(group.total) }}</span></td>
          <td class="number" :title="group.total.count.toLocaleString(locale)">{{ group.total.count.toLocaleString(locale) }}</td>
          <td v-for="share in group.shares" :key="share.metric" class="number muted share-cell" :data-metric="share.metric">
            <div class="usage-share">
              <span class="usage-share-value">{{ percent(share.value) }}</span>
              <span v-if="share.value !== null" class="usage-share-track" aria-hidden="true"><span :style="{ width: `${share.value * 100}%` }" /></span>
            </div>
          </td>
          <td v-if="grouping !== 'model'" class="muted secondary-column"><span :title="grouping === 'session' ? dateText(group.last, true) : group.subtitle">{{ grouping === 'session' ? dateText(group.last) : group.subtitle }}</span></td>
        </tr></tbody>
      </table><div v-if="!groups.length" class="empty-state">{{ state.usage.scannedAt === null ? t('尚未读取本机日志') : search ? t('没有匹配的记录') : t('此时间范围没有用量记录') }}</div></div>
      <TablePagination v-show="!pending" v-model:page="tablePage" v-model:page-size="pageSize" :total="groupCount" />
      </template>
    </section>
    <UsageActivity v-if="overview && hasUsageResult && (nativeOverview?.hasHistory || annualRecords.length)" :activity="nativeOverview?.activity" :records="annualRecords" :now="chart.now" @select="openTimeRecords" @range="(from, to) => emit('showRange', from, to)" />
    <UsageDetailDialog v-if="detail && detailKey" :key="detailKey" :title="detail.name" :filter :group-key="detailKey" :kind="grouping" :records="detail.records" :session-scope="detail.scope" :state="detail.state" @close="detailKey = null" />
  </div>
</template>

<style scoped>
.quick-filters { display: flex; gap: 4px; flex-wrap: wrap; border-top: 1px solid var(--border); padding: 7px 12px; }
.quick-filters [aria-pressed=true] { background: color-mix(in srgb, var(--primary) 13%, transparent); color: color-mix(in srgb, var(--primary) 60%, var(--foreground)); }
</style>

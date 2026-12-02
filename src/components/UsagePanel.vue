<script setup lang="ts">
import { locale, t } from '@/lib/i18n'
import { computed, nextTick, ref, watch } from 'vue'
import { useMutationObserver } from '@vueuse/core'
import { groupBy as groupRecords } from '@pmun/utils'
import { ChevronLeft, ChevronRight, CircleHelp, Search } from '@lucide/vue'
import { TooltipProvider, TooltipRoot, TooltipTrigger, TooltipPortal, TooltipContent } from 'reka-ui'
import { format, type EChartsCoreOption } from 'echarts/core'
import type { CustomSeriesOption } from 'echarts/charts'
import type { AppSnapshot, Metric, Page, UsageRecord, UsageService } from '@/types'
import { basename, compareSummaries, costCardTitle, costColumnLabel, costLabel, costTooltip, dateText, dateTimeKey, dayKey, metricShare, metricValue, modelName, money, percent, serviceName, shortTokens, shiftDay, startOfDay, summarize, summaryAmount, summaryMoney, usageDate, type UsageEntry, type Summary } from '@/lib/usage'
import { canRestoreModelFilters, chartReturn, openModelSummary, restoreModelFilters, usageScope, openChartRecords, overviewGroupBy, overviewTrendMetric, parseUsageDateTime, syncOverviewToDetails, usageRanges, usageService, useUsageScope, useUsageFilters, type UsageSort } from '@/lib/usage-filters'
import { isPreview, systemCommand } from '@/lib/app'
import { usageRecordsCsv } from '@/lib/usage-csv'
import { compareTableNumbers, useTablePagination } from '@/lib/table'
import TablePagination from './TablePagination.vue'
import TableSortButton from './TableSortButton.vue'
import UsageRecordTable from './UsageRecordTable.vue'
import DetailColumnsMenu from './DetailColumnsMenu.vue'
import { Button } from '@/components/ui/button'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import Chart from './Chart.vue'
import AnimatedNumber from './AnimatedNumber.vue'
import UsageComparison from './UsageComparison.vue'
import SlidingSelection from './SlidingSelection.vue'
import UsageDetailDialog from './UsageDetailDialog.vue'
import antigravityIcon from '@/assets/antigravity.svg?url'

const props = defineProps<{ state: AppSnapshot; page: Page; clock: { now: number; calendar: string } }>()
const emit = defineEmits<{ navigate: [page: Page] }>()
const { view, period, metric, sort, direction, model, search, start, end } = useUsageFilters(() => props.page)
const groupBy = overviewGroupBy
const trendMetric = overviewTrendMetric
function readHeatmapColors() {
  const styles = getComputedStyle(document.documentElement)
  return { background: styles.getPropertyValue('--card').trim(), empty: styles.getPropertyValue('--secondary').trim() }
}
const heatmapColors = ref(readHeatmapColors())
useMutationObserver(document.documentElement, () => { heatmapColors.value = readHeatmapColors() }, { attributes: true, attributeFilter: ['class'] })
const services = [{ id: 'codex', name: 'Codex', color: '#3279bd' }, { id: 'antigravity', name: 'Antigravity', color: '#448d86' }] as const
const selectedServices = computed(() => services.filter(service => usageService.value === 'all' || service.id === usageService.value))
const { allDevices, serviceEntries, sourceAvailable } = useUsageScope(() => props.page)
const summaryHeading = ref<HTMLElement | null>(null)
const grouping = computed(() => props.page === 'details' ? view.value : allDevices.value ? 'model' : groupBy.value)
const now = computed(() => allDevices.value ? Math.floor(props.clock.now / 60) * 60 : props.clock.now)
const cutoff = computed(() => allDevices.value ? now.value : props.clock.now + 1)
const detailKey = ref<string | null>(null)
const tableScroll = ref<HTMLElement | null>(null)
watch([() => props.page, grouping, usageService], () => { detailKey.value = null })
watch(grouping, value => { if (value !== 'session' && sort.value === 'last') { sort.value = metric.value; direction.value = 'desc' } }, { immediate: true })
const customRange = computed(() => {
  const from = parseUsageDateTime(start.value), to = parseUsageDateTime(end.value)
  return from !== null && to !== null && from < to ? { from, to } : null
})
const range = computed(() => {
  const today = startOfDay(new Date(now.value * 1000))
  if (period.value === 'all') return { from: 0, to: cutoff.value, days: 0 }
  if (period.value === '24h') return { from: now.value - 86400, to: now.value, days: 0 }
  if (period.value === 'custom') {
    if (!customRange.value) return null
    return { from: customRange.value.from, to: Math.min(customRange.value.to, cutoff.value), days: 0 }
  }
  let from = today, to = shiftDay(today, 1)
  if (period.value === 'yesterday') { from = shiftDay(today, -1); to = today }
  else if (period.value === '7' || period.value === '30') from = shiftDay(today, 1 - Number(period.value))
  const days = Math.round((Date.UTC(to.getFullYear(), to.getMonth(), to.getDate()) - Date.UTC(from.getFullYear(), from.getMonth(), from.getDate())) / 86400000)
  // Ranges are end-exclusive. Include records timestamped at the current millisecond.
  const endExclusive = !allDevices.value && period.value === 'today' ? (Math.floor(now.value * 1000) + 1) / 1000 : cutoff.value
  return { from: from.getTime() / 1000, to: Math.min(to.getTime() / 1000, endExclusive), days }
})
const rangeText = computed(() => {
  if (!range.value || period.value === 'all') return ''
  const start = new Date(range.value.from * 1000)
  if (period.value === 'custom' || period.value === '24h') {
    const end = new Date(range.value.to * 1000)
    const precise = period.value === 'custom'
    const options: Intl.DateTimeFormatOptions = { year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit' }
    if (precise && (start.getSeconds() || end.getSeconds() || start.getMilliseconds() || end.getMilliseconds())) options.second = '2-digit'
    if (precise && (start.getMilliseconds() || end.getMilliseconds())) options.fractionalSecondDigits = 3
    const format = new Intl.DateTimeFormat(locale.value, options)
    return `${format.format(start)} — ${format.format(end)}`
  }
  const first = start.toLocaleDateString(locale.value)
  const last = shiftDay(start, Math.max(0, range.value.days - 1)).toLocaleDateString(locale.value)
  return first === last ? first : `${first} — ${last}`
})
const availableRecords = computed(() => serviceEntries.value.filter(record => allDevices.value ? usageDate(record) < now.value : usageDate(record) <= now.value))
const noUsageText = computed(() => allDevices.value ? t('尚未取得同步用量') : t('尚未读取本机日志'))
const hasUsageResult = computed(() => sourceAvailable.value && range.value !== null)
const models = computed(() => [...new Set([...availableRecords.value.map(record => record.model), ...(model.value === 'all' ? [] : [model.value])])].sort())
watch(allDevices, () => { detailKey.value = null })
const inModel = (record: UsageEntry) => model.value === 'all' || record.model === model.value
const entries = computed(() => {
  if (!range.value) return []
  const { from, to } = range.value
  return availableRecords.value.filter(record => usageDate(record) >= from && usageDate(record) < to && inModel(record))
})
const records = computed(() => entries.value.filter((entry): entry is UsageRecord => 'session' in entry))
const total = computed(() => summarize(entries.value))
const tokenBreakdown = computed(() => [
  { label: t('新增输入'), value: total.value.input, known: total.value.inputKnown },
  { label: t('输出'), value: total.value.output, known: total.value.outputKnown },
  { label: t('缓存命中'), value: total.value.cached, known: total.value.cachedKnown },
  { label: t('缓存写入'), value: total.value.cacheWrite, known: total.value.cacheWriteKnown },
].map(({ label, value, known }) => ({ label, value: hasUsageResult.value && (known || value > 0) ? value : null })))
const previous = computed(() => {
  if (!range.value || period.value === 'all' || range.value.to <= range.value.from) return null
  const duration = period.value === 'custom' ? customRange.value!.to - customRange.value!.from : 86400
  const from = range.value.days ? shiftDay(new Date(range.value.from * 1000), -range.value.days).getTime() / 1000 : range.value.from - duration
  const to = range.value.days ? shiftDay(new Date(range.value.to * 1000), -range.value.days).getTime() / 1000 : range.value.to - duration
  return { from, to, total: summarize(availableRecords.value.filter(record => usageDate(record) >= from && usageDate(record) < to && inModel(record))) }
})
const byHour = computed(() => period.value === 'today' || period.value === 'yesterday' || period.value === '24h' || period.value === 'custom' && customRange.value !== null && customRange.value.to - customRange.value.from <= 86400)
const hourlyAcrossDays = computed(() => byHour.value && range.value && dayKey(new Date(range.value.from * 1000)) !== dayKey(new Date((range.value.to - 0.001) * 1000)))
const buckets = computed(() => {
  if (!range.value) return []
  const values = groupRecords(entries.value, record => {
    const date = new Date(usageDate(record) * 1000)
    if (!byHour.value) return dayKey(date)
    date.setMinutes(0, 0, 0)
    return String(date.getTime() / 1000)
  })
  if (byHour.value) {
    const first = new Date(range.value.from * 1000); first.setMinutes(0, 0, 0)
    const to = period.value === 'today' || period.value === 'yesterday' ? shiftDay(startOfDay(first), 1).getTime() / 1000 : range.value.to
    for (let hour = first.getTime() / 1000; hour < to; hour += 3600) values[String(hour)] ??= []
  } else if (period.value !== 'all' && range.value.to - range.value.from <= 366 * 86400) {
    for (let day = startOfDay(new Date(range.value.from * 1000)); day.getTime() / 1000 < range.value.to; day = shiftDay(day, 1)) values[dayKey(day)] ??= []
  }
  return Object.entries(values).sort(([a], [b]) => byHour.value ? Number(a) - Number(b) : a.localeCompare(b)).map(([key, records]) => ({
    key, total: summarize(records),
    models: model.value === 'all' ? Object.values(groupRecords(records, record => `${record.service}:${record.model}`)).map(items => ({
      name: items[0]!.model, service: items[0]!.service, total: summarize(items),
    })) : [],
    codex: summarize(records.filter(record => record.service === 'codex')),
    antigravity: summarize(records.filter(record => record.service === 'antigravity')),
  }))
})
const rankedModels = computed(() => {
  const servicesByModel = new Map<string, Set<string>>()
  for (const bucket of buckets.value) {
    for (const { name, service } of bucket.models) {
      const owners = servicesByModel.get(name) ?? new Set<string>()
      owners.add(service)
      servicesByModel.set(name, owners)
    }
  }
  return buckets.value.map(bucket => bucket.models
    .filter(item => trendMetric.value === 'tokens' || item.total.priced)
    .sort((a, b) => compareSummaries(a.total, b.total, trendMetric.value) || a.name.localeCompare(b.name))
    .slice(0, 3)
    .map(item => {
      const name = modelName(item.name)
      return { ...item, name: servicesByModel.get(item.name)!.size > 1 ? `${name} · ${serviceName(item.service)}` : name }
    }))
})
function trendTooltip(params: { dataIndex: number } | { dataIndex: number }[]) {
  const index = Array.isArray(params) ? params[0]?.dataIndex : params.dataIndex
  if (index === undefined) return ''
  const bucket = buckets.value[index]!
  const date = byHour.value ? dateText(Number(bucket.key)) : new Date(`${bucket.key}T00:00:00`).toLocaleDateString(locale.value)
  const metric = trendMetric.value
  const value = (summary: Summary, kind: Metric) => kind === 'tokens' ? `${summary.tokens.toLocaleString(locale.value)} Tokens` : summaryMoney(summary)
  const totalsRow = (name: string, summary: Summary) => `<span>${name}</span><b>${value(summary, metric)}</b><span>${value(summary, metric === 'tokens' ? 'cost' : 'tokens')}</span>`
  const services = selectedServices.value
  const heading = totalsRow(services.length === 1 ? services[0]!.name : t('合计'), bucket.total)
  const breakdown = services.length === 1 ? '' : services.map(service => totalsRow(service.name, bucket[service.id])).join('')
  const models = rankedModels.value[index]!.map(item => `<span>${format.encodeHTML(item.name)}</span><b>${value(item.total, metric)}</b><span>${percent(metricShare(item.total, bucket.total, metric))}</span>`).join('')
  const coverage = bucket.total.priced && bucket.total.unpriced ? ` · ${t('{count} 条未定价', { count: bucket.total.unpriced.toLocaleString(locale.value) })}` : ''
  return `<div class="trend-tip"><div class="trend-tip-date">${date}${coverage}</div><div class="trend-tip-grid trend-tip-totals">${heading}${breakdown}</div>`
    + (models ? `<div class="trend-tip-grid trend-tip-models">${models}</div>` : '') + '</div>'
}

// Use the elapsed part of each hour for both its bar and its hover area.
function todayTrend(midnight: number) {
  const hours = buckets.value.length
  const elapsed = (now.value - midnight) / 3600
  const observed = buckets.value.filter(bucket => Number(bucket.key) <= now.value)
  const spans = observed.map((_, index) => [index, Math.min(index + 1, elapsed)] as const)
  const series = selectedServices.value.map((service, serviceIndex): CustomSeriesOption => ({
    name: service.name, type: 'custom', itemStyle: { color: service.color }, encode: { x: [0, 1], y: [2, 3] },
    data: observed.map((bucket, index) => {
      const base = serviceIndex === 0 ? 0 : metricValue(bucket.codex, trendMetric.value)
      return [...spans[index]!, base, base + metricValue(bucket[service.id], trendMetric.value)]
    }),
    renderItem: (_, api) => {
      const [left, bottom] = api.coord([api.value(0), api.value(2)])
      const [right, top] = api.coord([api.value(1), api.value(3)])
      if (bottom === top) return
      const width = Math.min(30, (right! - left!) * 0.7)
      return { type: 'rect', shape: { x: (left! + right! - width) / 2, y: top!, width, height: bottom! - top! }, style: { fill: service.color } }
    },
    ...(serviceIndex === 0 && {
      markArea: { label: { show: false }, emphasis: { disabled: true }, itemStyle: { color: 'transparent' }, data: spans.map(([start, end]) => [{ xAxis: start }, { xAxis: end }]) },
      markLine: { silent: true, symbol: 'none', precision: -1, label: { formatter: t('现在'), position: 'end', fontSize: 11 }, lineStyle: { color: '#888', width: 1, opacity: 0.65, type: 'solid' }, data: [{ xAxis: elapsed }] },
    }),
  }))
  return {
    xAxis: { type: 'value', min: 0, max: hours, interval: 1, axisTick: { show: false }, axisLine: { show: false }, splitLine: { show: false }, axisLabel: { hideOverlap: true, formatter: (hour: number) => hour === hours && locale.value === 'zh-CN' ? '24:00' : new Date((midnight + hour * 3600) * 1000).toLocaleTimeString(locale.value, { hour: '2-digit', minute: '2-digit' }) } },
    series,
  }
}
const trend = computed<EChartsCoreOption>(() => ({
  grid: { left: 54, right: 20, top: period.value === 'today' ? 40 : 30, bottom: 35 },
  legend: { top: 0, selectedMode: false, icon: 'roundRect' },
  tooltip: { trigger: period.value === 'today' ? 'item' : 'axis', renderMode: 'html', appendTo: 'body', transitionDuration: 0, hideDelay: 0, formatter: trendTooltip },
  yAxis: { type: 'value', name: trendMetric.value === 'tokens' ? 'Tokens' : `${costLabel(total.value)} ($)`, min: 0, splitNumber: 3, axisLabel: { formatter: (value: number) => trendMetric.value === 'tokens' ? shortTokens(value) : money(String(value)) }, splitLine: { lineStyle: { color: '#88888820' } } },
  ...(period.value === 'today' && range.value ? todayTrend(range.value.from) : {
    xAxis: { type: 'category', data: buckets.value.map(bucket => bucket.key), axisTick: { show: false }, axisLine: { show: false }, axisLabel: { hideOverlap: true, formatter: (value: string) => {
      if (!byHour.value) return new Date(`${value}T00:00:00`).toLocaleDateString(locale.value, { month: 'numeric', day: 'numeric' })
      if (hourlyAcrossDays.value) return dateText(Number(value))
      return new Date(Number(value) * 1000).toLocaleTimeString(locale.value, { hour: '2-digit', minute: '2-digit' })
    } } },
    series: selectedServices.value.map(service => ({
      name: service.name, type: 'bar', stack: 'usage', barMaxWidth: 30, itemStyle: { color: service.color },
      data: buckets.value.map(bucket => {
        const summary = bucket[service.id]
        return trendMetric.value === 'cost' && summary.count && !summary.priced ? null : metricValue(summary, trendMetric.value)
      }),
    })),
  }),
}))
const showTrend = computed(() => hasUsageResult.value && (
  total.value.count ? trendMetric.value === 'tokens' || total.value.priced > 0 : period.value === 'today'
))
function grouped(kind: string) {
  const values = new Map<string, UsageRecord[]>()
  for (const record of records.value) {
    const value = kind === 'session' ? record.session : kind === 'project' ? props.state.usage.projectRoots[record.project] ?? record.project : record.model
    const key = `${record.service}:${value}`
    const bucket = values.get(key) ?? []; bucket.push(record); values.set(key, bucket)
  }
  return [...values].map(([key, records]) => {
    const project = props.state.usage.projectRoots[records[0]!.project] ?? records[0]!.project
    const first = records[0]!
    const sessionTitle = kind === 'session' && first.service === 'codex' ? props.state.usage.sessionTitles[first.session] : undefined
    return { key, model: first.model, service: first.service as UsageService, project, records, total: summarize(records), name: kind === 'session' ? sessionTitle || basename(project) : kind === 'project' ? basename(project) : modelName(first.model), subtitle: kind === 'session' ? `${serviceName(first.service)}${sessionTitle ? ` · ${basename(project)}` : ''} · ${first.session.slice(0, 12)}` : kind === 'project' ? `${serviceName(first.service)} · ${project || t('未知目录')}` : serviceName(first.service), last: records.reduce((latest, record) => Math.max(latest, record.date), 0) }
  }).sort((a, b) => compareSummaries(a.total, b.total, metric.value))
}
const groups = computed(() => {
  const rows = allDevices.value
    ? Object.entries(groupRecords(entries.value, row => `${row.service}:${row.model}`)).map(([key, entries]) => {
      const { service, model } = entries[0]!
      return { key, model, service: service as UsageService, name: modelName(model), subtitle: serviceName(service), project: '', records: [], total: summarize(entries), last: 0 }
    })
    : grouped(grouping.value)
  return rows.filter(group => props.page === 'overview' || !search.value.trim() || `${group.name} ${group.key} ${group.project}`.toLowerCase().includes(search.value.trim().toLowerCase())).sort((a, b) => {
    const key = sort.value
    const aValue = key === 'last' ? a.last : key === 'cost' ? (a.total.priced ? Number(a.total.amount) : null) : a.total[key]
    const bValue = key === 'last' ? b.last : key === 'cost' ? (b.total.priced ? Number(b.total.amount) : null) : b.total[key]
    return compareTableNumbers(aValue, bValue, direction.value) || a.key.localeCompare(b.key)
  })
})
const { page: tablePage, pageSize, pageRows } = useTablePagination(groups, 'usage.summary.pageSize.v1')
watch([() => props.page, grouping, allDevices, usageService, period, model, search, start, end, sort, direction], () => { tablePage.value = 1 })
watch([tablePage, pageSize, grouping, usageService, period, model, search, start, end, sort, direction], () => { tableScroll.value?.scrollTo(0, 0) }, { flush: 'post' })
function selectSort(key: UsageSort) {
  direction.value = sort.value === key && direction.value === 'desc' ? 'asc' : 'desc'
  sort.value = key
  if (key === 'tokens' || key === 'cost') metric.value = key
}
const sortState = (key: UsageSort) => sort.value === key ? direction.value === 'asc' ? 'ascending' : 'descending' : 'none'
const recordView = computed(() => props.page === 'details' && view.value === 'record')
const matchingRecords = computed(() => {
  const query = search.value.trim().toLowerCase()
  return records.value.filter(record => !query || `${record.service === 'codex' ? props.state.usage.sessionTitles[record.session] ?? '' : ''} ${record.service} ${serviceName(record.service)} ${record.session} ${record.id} ${record.project} ${props.state.usage.projectRoots[record.project] ?? ''} ${record.model} ${modelName(record.model)}`.toLowerCase().includes(query))
})
const recordFilterKey = computed(() => JSON.stringify([usageService.value, period.value, model.value, start.value, end.value, search.value]))
const summaryTotal = computed(() => recordView.value ? summarize(matchingRecords.value) : props.page === 'details' && search.value.trim() ? summarize(groups.value.flatMap(group => group.records)) : total.value)
const currentCost = computed(() => hasUsageResult.value ? summaryAmount(summaryTotal.value) : null)
const previousCost = computed(() => previous.value ? summaryAmount(previous.value.total) : null)
function pricingCoverage(summary: Summary) {
  return summary.count ? t('已计价 {priced}/{count} 条', { priced: summary.priced.toLocaleString(locale.value), count: summary.count.toLocaleString(locale.value) }) : t('无记录')
}
const costCoverage = computed(() => {
  if (currentCost.value === null) return null
  const current = summaryTotal.value
  const prior = props.page === 'overview' && previousCost.value !== null ? previous.value?.total : null
  if (!current.unpriced && !prior?.unpriced) return null
  return { current: pricingCoverage(current), previous: prior ? pricingCoverage(prior) : null }
})
const shareMetrics = computed<Metric[]>(() => grouping.value === 'model' ? ['tokens', 'cost'] : [metric.value])
const summaryRows = computed(() => pageRows.value.map(group => ({
  ...group, shares: shareMetrics.value.map(metric => ({ metric, value: metricShare(group.total, summaryTotal.value, metric) })),
})))
const tokenColumnWidth = computed(() => `calc(${groups.value.reduce((width, group) => Math.max(width, group.total.tokens.toLocaleString(locale.value).length), 14)}ch + 26px)`)
const heatmapDays = computed(() => {
  if (!range.value) return []
  const earliest = period.value === 'all' ? entries.value.reduce((date, record) => Math.min(date, usageDate(record)), range.value.to) : range.value.from
  const days = groupRecords(entries.value, record => dayKey(new Date(usageDate(record) * 1000)))
  for (let day = startOfDay(new Date(earliest * 1000)); day.getTime() / 1000 < range.value.to; day = shiftDay(day, 1)) days[dayKey(day)] ??= []
  return Object.entries(days).sort(([a], [b]) => a.localeCompare(b)).map(([day, records]) => {
    const summary = summarize(records)
    return { value: [day, summary.tokens] as [string, number], summary }
  })
})
const heatmap = computed<EChartsCoreOption>(() => {
  if (!range.value) return {}
  const last = startOfDay(new Date((range.value.to - 0.001) * 1000))
  const earliest = heatmapDays.value[0]?.value[0] ?? dayKey(last)
  const first = new Date(Math.min(new Date(`${earliest}T00:00:00`).getTime(), shiftDay(last, -370).getTime()))
  const data = heatmapDays.value
  return {
    tooltip: { renderMode: 'html', appendTo: 'body', formatter: (params: { dataIndex: number }) => {
      const day = data[params.dataIndex]!, summary = day.summary
      const date = new Date(`${day.value[0]}T00:00:00`).toLocaleDateString(locale.value)
      return `${date}<br>${summary.tokens.toLocaleString(locale.value)} Tokens<br>${costLabel(summary)} · ${summaryMoney(summary)}`
    } },
    visualMap: { show: false, min: 0, max: Math.max(1, ...data.map(item => item.summary.tokens)), inRange: { color: [heatmapColors.value.empty, '#a3d1ca', '#679e94', '#33786c'] } },
    calendar: {
      top: 28, left: 32, right: 8, bottom: 4, range: [dayKey(first), dayKey(last)], cellSize: ['auto', 15],
      splitLine: { show: false }, itemStyle: { color: heatmapColors.value.empty, borderWidth: 2, borderColor: heatmapColors.value.background }, yearLabel: { show: false },
      dayLabel: { firstDay: 1, nameMap: locale.value === 'zh-CN' ? 'ZH' : 'EN', fontSize: 10, color: '#888' }, monthLabel: { nameMap: locale.value === 'zh-CN' ? 'ZH' : 'EN', color: '#888', fontSize: 11 },
    },
    series: [{ type: 'heatmap', coordinateSystem: 'calendar', data }],
  }
})
const detail = computed(() => detailKey.value ? groups.value.find(group => group.key === detailKey.value) : undefined)
const exporting = ref(false)
async function exportRecords() {
  const contents = usageRecordsCsv(matchingRecords.value)
  if (isPreview) {
    const link = document.createElement('a')
    link.href = URL.createObjectURL(new Blob([contents], { type: 'text/csv;charset=utf-8' }))
    link.download = 'codex-quota-usage.csv'
    link.click()
    setTimeout(() => URL.revokeObjectURL(link.href), 0)
    return
  }
  exporting.value = true
  await systemCommand('save_usage_csv', { contents })
  exporting.value = false
}
function openInDetails(targetView: 'session' | 'project') { syncOverviewToDetails(targetView); emit('navigate', 'details') }
function openTimeRecords(from: number, to: number) {
  if (!range.value) return
  const start = Math.max(from, range.value.from), end = Math.min(to, range.value.to)
  if (start >= end) return
  if (allDevices.value) {
    openModelSummary({ period: 'custom', start: dateTimeKey(new Date(start * 1000)), end: dateTimeKey(new Date(end * 1000)) })
    void nextTick(() => summaryHeading.value?.focus())
    return
  }
  openChartRecords(start, end)
  emit('navigate', 'details')
}
function openTrendRecords(index: number) {
  const bucket = buckets.value[index]
  if (!bucket) return
  const from = byHour.value ? new Date(Number(bucket.key) * 1000) : new Date(`${bucket.key}T00:00:00`)
  openTimeRecords(from.getTime() / 1000, byHour.value ? from.getTime() / 1000 + 3600 : shiftDay(from, 1).getTime() / 1000)
}
function openHeatmapRecords(index: number) {
  const day = heatmapDays.value[index]
  if (!day) return
  const from = new Date(`${day.value[0]}T00:00:00`)
  openTimeRecords(from.getTime() / 1000, shiftDay(from, 1).getTime() / 1000)
}
</script>

<template>
  <div class="usage-page" :class="{ 'table-page': page !== 'overview' }">
    <div class="usage-filters">
      <div class="filter-bar">
        <SlidingSelection v-slot="{ highlight }" :selection="usageService" class="segmented service-filter" role="group" :aria-label="t('服务筛选')">
          <component :is="highlight ? 'span' : 'label'" class="segment-option" :data-selected="usageService === 'all'"><input v-if="!highlight" v-model="usageService" class="sr-only" type="radio" name="usage-service" value="all" :aria-label="t('全部服务')" />{{ t('全部') }}</component>
          <component :is="highlight ? 'span' : 'label'" v-for="service in services" :key="service.id" class="segment-option service-option" :data-selected="usageService === service.id" :title="service.name">
            <input v-if="!highlight" v-model="usageService" class="sr-only" type="radio" name="usage-service" :value="service.id" :aria-label="service.name" />
            <span v-if="service.id === 'codex'" class="service-icon codex-icon" aria-hidden="true" />
            <img v-else class="service-icon" :src="antigravityIcon" alt="" aria-hidden="true" />
          </component>
        </SlidingSelection>
        <SlidingSelection v-slot="{ highlight }" :selection="period" class="segmented" role="group" :aria-label="t('时间范围')">
          <component :is="highlight ? 'span' : 'label'" v-for="item in usageRanges" :key="item.value" class="segment-option" :data-selected="period === item.value"><input v-if="!highlight" v-model="period" class="sr-only" type="radio" name="date-range" :value="item.value" />{{ t(item.label) }}</component>
        </SlidingSelection>
        <div class="filter-spacer" />
        <label class="sr-only" for="model-filter">{{ t('模型') }}</label>
        <NativeSelect id="model-filter" :model-value="model" @change="model = ($event.target as HTMLSelectElement).value"><NativeSelectOption value="all">{{ t('全部模型') }}</NativeSelectOption><NativeSelectOption v-for="item in models" :key="item" :value="item">{{ modelName(item) }}</NativeSelectOption></NativeSelect>
      </div>
      <template v-if="period === 'custom'">
        <div class="date-range"><label>{{ t('开始') }} <input v-model="start" type="datetime-local" :step="allDevices ? 60 : 'any'" :max="end" required :aria-invalid="!customRange" :aria-describedby="!customRange ? 'usage-range-error' : undefined" /></label><span>—</span><label>{{ t('结束') }} <input v-model="end" type="datetime-local" :step="allDevices ? 60 : 'any'" :min="start" required :aria-invalid="!customRange" :aria-describedby="!customRange ? 'usage-range-error' : undefined" /></label></div>
        <p v-if="!customRange" id="usage-range-error" class="date-range-error" role="alert">{{ t('请输入完整的开始、结束时间，且结束时间须晚于开始时间。') }}</p>
      </template>
      <div class="source-line">
        <div class="source-label">
          <template v-if="state.usageSync.enabled && page === 'overview'">
            <label for="usage-scope">{{ t('统计范围') }}</label>
            <NativeSelect id="usage-scope" v-model="usageScope"><NativeSelectOption value="all">{{ t('所有设备') }}</NativeSelectOption><NativeSelectOption value="local">{{ t('本机') }}</NativeSelectOption></NativeSelect>
          </template>
          <span v-else :title="state.usage.source">{{ state.usageSync.enabled ? t('本机') : t('本机日志') }}</span>
          <span v-if="rangeText"> · {{ rangeText }}</span>
          <TooltipProvider :delay-duration="200"><TooltipRoot>
            <TooltipTrigger as-child><Button variant="ghost" size="icon-xs" class="source-info-trigger" :aria-label="t('统计范围说明')"><CircleHelp :size="12" /></Button></TooltipTrigger>
            <TooltipPortal><TooltipContent class="source-info-tooltip" side="bottom" align="start" :side-offset="6">{{ allDevices ? t('包括本机和此文件夹内已同步的用量。按本地时间统计至最近结束的整分钟。') : t('包含本机已采集历史，可能来自多个账号；不代表当前账号或其他设备的全部用量。时间按本地时区计算，包含开始、不包含结束。') }}</TooltipContent></TooltipPortal>
          </TooltipRoot></TooltipProvider>
        </div>
        <Button v-if="allDevices && canRestoreModelFilters" variant="ghost" size="sm" @click="restoreModelFilters"><ChevronLeft :size="13" />{{ t('返回原筛选') }}</Button>
        <Button v-if="page === 'details' && chartReturn" variant="ghost" size="sm" @click="emit('navigate', chartReturn.page)"><ChevronLeft :size="13" />{{ chartReturn.page === 'quota' ? t('返回额度趋势') : t('返回图表') }}</Button>
      </div>
    </div>
    <div v-if="page === 'overview'" class="summary-cards">
      <div class="summary-card tokens-card">
        <div class="summary-reading">
          <span class="metric-label">{{ t('总 Tokens') }}</span>
          <strong class="card-value" :title="!sourceAvailable ? noUsageText : undefined"><AnimatedNumber :value="hasUsageResult ? summaryTotal.tokens : null" /></strong>
          <UsageComparison v-if="hasUsageResult && previous" kind="tokens" :current="summaryTotal.tokens" :previous="previous.total.tokens" :title="t('上期：{value}', { value: `${previous.total.tokens.toLocaleString(locale)} Tokens` })" />
        </div>
        <dl class="summary-footer summary-counts">
          <div v-for="item in tokenBreakdown" :key="item.label">
            <dt>{{ item.label }}</dt>
            <dd :title="item.value?.toLocaleString(locale)">{{ item.value === null ? '—' : shortTokens(item.value) }}</dd>
          </div>
        </dl>
      </div>
      <div class="summary-card" :title="costCardTitle(summaryTotal)">
        <div class="summary-reading">
          <span class="metric-label">{{ costLabel(summaryTotal) }}<template v-if="costCoverage"> · {{ costCoverage.current }}</template></span>
          <strong class="card-value" :title="hasUsageResult ? costTooltip(summaryTotal) : undefined" :class="{ 'unpriced-text': hasUsageResult && summaryTotal.count && !summaryTotal.priced }"><AnimatedNumber :value="currentCost" kind="money" :empty="hasUsageResult ? t('未定价') : '—'" /></strong>
          <div v-if="currentCost !== null && previousCost !== null && previous" class="cost-comparison">
            <UsageComparison kind="money" :current="currentCost" :previous="previousCost" :title="t('上期：{value}', { value: costTooltip(previous.total) })" />
            <span v-if="costCoverage?.previous" class="metric-note">{{ t('上期：{value}', { value: costCoverage.previous }) }}</span>
          </div>
        </div>
        <div class="summary-footer cost-notes">
          <span>{{ t('API 等价估算') }}</span>
          <span v-if="range && hasUsageResult && previous">{{ t('上期 {range}', { range: `${dateText(previous.from)} — ${dateText(previous.to - (range.days ? 1 : 0))}` }) }}</span>
        </div>
      </div>
      <div class="summary-card">
        <div class="summary-reading">
          <span class="metric-label" :title="t('缓存命中 ÷ 全部输入')">{{ t('缓存命中率') }}</span>
          <strong class="card-value"><AnimatedNumber :value="hasUsageResult ? summaryTotal.hitRate : null" kind="rate" /></strong>
          <div v-if="hasUsageResult && summaryTotal.hitRate !== null" class="quota-track hit-rate-track" aria-hidden="true"><div :style="{ width: `${summaryTotal.hitRate * 100}%` }" /></div>
        </div>
        <dl class="summary-footer summary-counts">
          <div v-if="!allDevices"><dt>{{ t('对话数') }}</dt><dd>{{ hasUsageResult ? summaryTotal.sessions.toLocaleString(locale) : '—' }}</dd></div>
          <div><dt>{{ t('记录数') }}</dt><dd>{{ hasUsageResult ? summaryTotal.count.toLocaleString(locale) : '—' }}</dd></div>
        </dl>
      </div>
    </div>
    <div v-else class="surface summary-bar">
      <div class="summary-bar-item"><span class="metric-label">{{ t('总 Tokens') }}</span><strong>{{ hasUsageResult ? summaryTotal.tokens.toLocaleString(locale) : '—' }}</strong></div>
      <div class="summary-bar-item" :title="costCardTitle(summaryTotal)"><span class="metric-label">{{ costLabel(summaryTotal) }}</span><strong :class="{ 'unpriced-text': hasUsageResult && summaryTotal.count && !summaryTotal.priced }">{{ hasUsageResult ? summaryMoney(summaryTotal) : '—' }}</strong><small class="metric-note">{{ t('API 等价估算') }}<template v-if="costCoverage"> · {{ costCoverage.current }}</template></small></div>
      <div class="summary-bar-item"><span class="metric-label">{{ t('对话数') }}</span><strong>{{ hasUsageResult ? summaryTotal.sessions.toLocaleString(locale) : '—' }}</strong></div>
      <div class="summary-bar-item" :title="t('缓存命中 ÷ 全部输入')"><span class="metric-label">{{ t('缓存命中率') }}</span><strong>{{ hasUsageResult ? percent(summaryTotal.hitRate) : '—' }}</strong></div>
    </div>
    <section v-if="range && page === 'overview'" class="surface chart-section">
      <div class="section-heading">
        <h2>{{ t('用量趋势') }}</h2>
        <div class="heading-actions">
          <SlidingSelection v-slot="{ highlight }" :selection="trendMetric" class="segmented" role="group" :aria-label="t('趋势指标')">
            <component :is="highlight ? 'span' : 'label'" v-for="item in [{ value: 'tokens', label: 'Tokens' }, { value: 'cost', label: t('费用') }]" :key="item.value" class="segment-option" :data-selected="trendMetric === item.value"><input v-if="!highlight" v-model="trendMetric" class="sr-only" type="radio" name="trend-metric" :value="item.value" />{{ item.label }}</component>
          </SlidingSelection>
        </div>
      </div>
      <Chart v-if="showTrend" :option="trend" :label="t(allDevices ? '按服务堆叠的{metric}趋势，{period}一柱，点击查看该时段的模型汇总' : '按服务堆叠的{metric}趋势，{period}一柱，点击查看该时段记录', { metric: trendMetric === 'tokens' ? 'Tokens' : t('已定价费用'), period: byHour ? t('每小时') : t('每日') })" :animations="state.settings.animations" @select="openTrendRecords" />
      <div v-else class="empty-state chart-empty">{{ !sourceAvailable ? noUsageText : !entries.length ? t('此时间范围没有用量记录') : t('此时间范围的记录尚未定价') }}</div>
    </section>
    <section v-show="range" class="surface table-surface" :class="{ 'overview-table': page === 'overview' }">
      <div class="section-heading">
        <template v-if="page === 'overview'">
          <div class="summary-table-heading">
            <h2 v-if="allDevices" ref="summaryHeading" tabindex="-1">{{ t('模型') }}</h2>
            <h2 v-else class="sr-only">{{ t('用量汇总') }}</h2>
            <SlidingSelection v-if="!allDevices" v-slot="{ highlight }" :selection="groupBy" class="segmented" role="group" :aria-label="t('汇总分组')">
              <component :is="highlight ? 'span' : 'label'" v-for="item in [{ value: 'model', label: t('模型') }, { value: 'project', label: t('项目') }, { value: 'session', label: t('对话') }]" :key="item.value" class="segment-option" :data-selected="groupBy === item.value"><input v-if="!highlight" v-model="groupBy" class="sr-only" type="radio" name="overview-group" :value="item.value" />{{ item.label }}</component>
            </SlidingSelection>
            <span class="count">{{ hasUsageResult ? t('{count} 项', { count: groups.length.toLocaleString(locale) }) : '—' }}</span>
          </div>
          <Button v-if="!allDevices && groupBy !== 'model'" variant="ghost" size="sm" @click="openInDetails(groupBy)">{{ t('在明细中查看') }}<ChevronRight :size="13" /></Button>
        </template>
        <template v-else>
          <SlidingSelection v-slot="{ highlight }" :selection="view" class="segmented" role="group" :aria-label="t('明细分组')">
            <component :is="highlight ? 'span' : 'label'" v-for="item in [{ value: 'record', label: t('按记录') }, { value: 'session', label: t('按对话') }, { value: 'project', label: t('按项目') }]" :key="item.value" class="segment-option" :data-selected="view === item.value"><input v-if="!highlight" v-model="view" class="sr-only" type="radio" name="detail-view" :value="item.value" @change="search = ''" />{{ item.label }}</component>
          </SlidingSelection>
          <div class="record-actions"><label class="search-box"><Search :size="14" /><input v-model="search" :placeholder="view === 'record' ? t('搜索对话、项目或模型') : view === 'session' ? t('搜索对话或项目') : t('搜索项目')" :aria-label="t('搜索')" /></label><template v-if="recordView"><DetailColumnsMenu :selected="state.settings.detailColumns" /><Button variant="outline" size="sm" :disabled="exporting || !matchingRecords.length" @click="exportRecords">{{ t('导出 CSV…') }}</Button></template></div>
        </template>
      </div>
      <UsageRecordTable v-if="recordView" :records="matchingRecords" :state="state" :reset-key="recordFilterKey" show-identity />
      <template v-else><div ref="tableScroll" class="table-scroll"><table class="usage-table" :class="{ 'project-table': grouping === 'project', 'model-table': grouping === 'model' }" :style="{ '--tokens-column-width': tokenColumnWidth }">
        <thead><tr>
          <th class="name-column">{{ grouping === 'session' ? t('对话') : grouping === 'project' ? t('项目') : t('模型') }}</th>
          <th v-if="grouping !== 'model'" class="secondary-column" :class="{ 'time-column': grouping === 'session' }" :aria-sort="grouping === 'session' ? sortState('last') : undefined"><TableSortButton v-if="grouping === 'session'" :label="t('最近用量')" :active="sort === 'last'" :direction="direction" @click="selectSort('last')" /><template v-else>{{ t('目录') }}</template></th>
          <th class="number count-column" :aria-sort="sortState('count')"><TableSortButton :label="t('记录数')" :active="sort === 'count'" :direction="direction" @click="selectSort('count')" /></th>
          <th class="number tokens-column" :aria-sort="sortState('tokens')"><TableSortButton label="Tokens" :active="sort === 'tokens'" :direction="direction" @click="selectSort('tokens')" /></th>
          <th class="number cost-column" :aria-sort="sortState('cost')"><TableSortButton :label="costColumnLabel(summaryTotal)" :active="sort === 'cost'" :direction="direction" @click="selectSort('cost')" /></th>
          <th v-for="shareMetric in shareMetrics" :key="shareMetric" class="number share-column">{{ shareMetric === 'tokens' ? t('Tokens 占比') : t('费用占比') }}</th>
          <th class="number cache-column" :aria-sort="sortState('hitRate')"><TableSortButton :label="t('缓存命中率')" :active="sort === 'hitRate'" :direction="direction" @click="selectSort('hitRate')" /></th>
        </tr></thead>
        <tbody><tr v-for="group in summaryRows" :key="group.key">
          <td><button class="table-link" :title="allDevices ? t('按 {model} 筛选', { model: group.name }) : `${group.name}\n${group.key}`" @click="allDevices ? openModelSummary({ model: group.model }, group.service) : detailKey = group.key"><span>{{ group.name }}<small v-if="grouping !== 'project'">{{ group.subtitle }}</small></span><ChevronRight :size="13" /></button></td>
          <td v-if="grouping !== 'model'" class="muted secondary-column"><span :title="grouping === 'session' ? dateText(group.last, true) : group.subtitle">{{ grouping === 'session' ? dateText(group.last) : group.subtitle }}</span></td>
          <td class="number" :title="group.total.count.toLocaleString(locale)">{{ group.total.count.toLocaleString(locale) }}</td>
          <td class="number">{{ group.total.tokens.toLocaleString(locale) }}</td>
          <td class="number" :title="group.total.unpriced ? `${costTooltip(group.total)} · ${pricingCoverage(group.total)}` : costTooltip(group.total)"><span :class="{ 'unpriced-text': group.total.count && !group.total.priced }">{{ summaryMoney(group.total) }}</span></td>
          <td v-for="share in group.shares" :key="share.metric" class="number muted share-cell">
            <div class="usage-share">
              <span class="usage-share-value">{{ percent(share.value) }}</span>
              <span v-if="share.value !== null" class="usage-share-track" aria-hidden="true"><span :style="{ width: `${share.value * 100}%` }" /></span>
            </div>
          </td>
          <td class="number muted">{{ percent(group.total.hitRate) }}</td>
        </tr></tbody>
      </table><div v-if="!groups.length" class="empty-state">{{ !sourceAvailable ? noUsageText : search ? t('没有匹配的记录') : t('此时间范围没有用量记录') }}</div></div>
      <TablePagination v-model:page="tablePage" v-model:page-size="pageSize" :total="groups.length" />
      </template>
    </section>
    <section v-if="range && page === 'overview'" class="surface heatmap-section">
      <div class="section-heading"><h2>{{ t('每日用量') }}</h2></div>
      <Chart v-if="hasUsageResult && heatmapDays.length" :option="heatmap" :label="t(allDevices ? '当前时间范围内每日 Tokens 用量热力图，点击日期查看当天的模型汇总' : '当前时间范围内每日 Tokens 用量热力图，点击日期查看当天记录')" :height="150" :animations="false" @select="openHeatmapRecords" />
      <div v-else class="empty-state">{{ hasUsageResult ? t('此时间范围没有用量记录') : noUsageText }}</div>
      <p v-if="hasUsageResult && heatmapDays.length" class="heatmap-legend">{{ t('低') }} <span class="heatmap-scale" /> {{ t('高') }}</p>
    </section>
    <UsageDetailDialog v-if="detail" :title="detail.name" :records="detail.records" :session-scope="grouping === 'session' && detail.records[0]?.service === 'codex' ? records : undefined" :state="state" @close="detailKey = null" />
  </div>
</template>

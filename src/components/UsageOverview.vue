<script setup lang="ts">
import { computed, ref, shallowRef, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { usePreferredDark } from '@vueuse/core'
import { groupBy as groupRecords } from '@pmun/utils'
import { ChartColumn, ChartLine } from '@lucide/vue'
import { format, type EChartsCoreOption } from 'echarts/core'
import type { CustomSeriesOption } from 'echarts/charts'
import { isPreview } from '@/lib/app'
import { locale, t } from '@/lib/i18n'
import { previewSessionCosts } from '@/lib/preview'
import { categoryTokens, compareSummaries, dateText, dayKey, metricShare, modelName, money, percent, serviceName, shiftDay, shortTokens, startOfDay, summarize, summaryAmount, summaryMoney, tokenCategories, type Summary } from '@/lib/usage'
import { overviewHitRate as showHit, overviewTrendGroup as stackBy, overviewTrendMetric as trendMetric, usageService } from '@/lib/usage-filters'
import type { SessionCosts, UsageRecord } from '@/types'
import Chart from './Chart.vue'
import SlidingSelection from './SlidingSelection.vue'
import UsageSummary from './UsageSummary.vue'

const props = defineProps<{
  records: UsageRecord[]
  total: Summary
  previous: { from: number; to: number; total: Summary } | null
  range: { from: number; to: number }
  byHour: boolean
  period: string
  model: string
  now: number
  animations: boolean
}>()
const emit = defineEmits<{ select: [from: number, to: number] }>()
const dark = usePreferredDark()
const services = [
  { kind: 'codex', label: 'Codex', color: '#3279bd' },
  { kind: 'antigravity', label: 'Antigravity', color: '#448d86' },
] as const
const legend = computed(() => stackBy.value === 'service'
  ? services.filter(service => usageService.value === 'all' || service.kind === usageService.value)
  : tokenCategories())

const buckets = computed(() => {
  const values = groupRecords(props.records, record => {
    const date = new Date(record.date * 1000)
    if (!props.byHour) return dayKey(date)
    date.setMinutes(0, 0, 0)
    return String(date.getTime() / 1000)
  })
  if (props.byHour) {
    const first = new Date(props.range.from * 1000); first.setMinutes(0, 0, 0)
    const to = props.period === 'today' || props.period === 'yesterday' ? shiftDay(startOfDay(first), 1).getTime() / 1000 : props.range.to
    for (let hour = first.getTime() / 1000; hour < to; hour += 3600) values[String(hour)] ??= []
  } else if (props.period !== 'all' && props.range.to - props.range.from <= 366 * 86400) {
    for (let day = startOfDay(new Date(props.range.from * 1000)); day.getTime() / 1000 < props.range.to; day = shiftDay(day, 1)) values[dayKey(day)] ??= []
  }
  return Object.entries(values).sort(([a], [b]) => props.byHour ? Number(a) - Number(b) : a.localeCompare(b)).map(([key, records]) => {
    const date = props.byHour ? new Date(Number(key) * 1000) : new Date(`${key}T00:00:00`)
    const from = date.getTime() / 1000
    const to = props.byHour ? from + 3600 : shiftDay(date, 1).getTime() / 1000
    return {
      key, previewCosts: isPreview ? previewSessionCosts(records) : undefined, from: Math.max(props.range.from, from), to: Math.min(to, props.range.to), total: summarize(records),
      models: props.model === 'all' ? Object.values(groupRecords(records, record => `${record.service}:${record.model}`)).map(items => ({
        name: items[0]!.model, service: items[0]!.service, total: summarize(items),
      })) : [],
      codex: summarize(records.filter(record => record.service === 'codex')),
      antigravity: summarize(records.filter(record => record.service === 'antigravity')),
    }
  })
})
const visibleBuckets = computed(() => buckets.value.filter(bucket => bucket.from < bucket.to))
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

interface UsageCosts { total: SessionCosts; buckets: SessionCosts[] }
const costs = shallowRef<UsageCosts>()
const costError = ref(false)
watch(buckets, async (items, _, onCleanup) => {
  costs.value = undefined
  costError.value = false
  if (!props.total.priced) return
  if (isPreview) {
    costs.value = { total: previewSessionCosts(props.records), buckets: items.map(item => item.previewCosts!) }
    return
  }
  let current = true
  onCleanup(() => { current = false })
  await invoke<UsageCosts>('usage_cost_buckets', {
    service: usageService.value === 'all' ? null : usageService.value,
    model: props.model === 'all' ? null : props.model,
    from: props.range.from,
    ends: items.map(item => item.to),
  }).then(
    value => { if (current) costs.value = value },
    () => { if (current) costError.value = true },
  )
}, { immediate: true })

const values = computed(() => buckets.value.map((bucket, index) => legend.value.map(({ kind }) => {
  if (kind === 'codex' || kind === 'antigravity') {
    const summary = bucket[kind]
    return trendMetric.value === 'tokens' ? summary.tokens : summaryAmount(summary)
  }
  if (trendMetric.value === 'tokens') return categoryTokens(bucket.total, kind)
  const amount = costs.value?.buckets[index]?.[kind]
  return amount == null ? null : Number(amount)
})))
const hasRate = computed(() => buckets.value.some(bucket => bucket.total.hitRate !== null))
const showRate = computed(() => showHit.value && hasRate.value)
const needsCosts = computed(() => trendMetric.value === 'cost' && stackBy.value === 'category')
function trendTooltip(params: { dataIndex: number } | { dataIndex: number }[]) {
  const index = Array.isArray(params) ? params[0]?.dataIndex : params.dataIndex
  if (index === undefined) return ''
  const bucket = buckets.value[index]
  const date = props.byHour ? dateText(bucket.from) : new Date(bucket.from * 1000).toLocaleDateString(locale.value)
  const total = bucket.total
  if (!total.count) return `<div class="trend-tip">${date} · ${t('无记录')}</div>`
  const coverage = total.unpriced ? ' · ' + t('{count} 条未定价', { count: total.unpriced.toLocaleString(locale.value) }) : ''
  const rows = legend.value.map((item, i) => {
    const value = values.value[index][i]
    const text = value === null ? '—' : trendMetric.value === 'cost' ? money(value) : value.toLocaleString(locale.value)
    return `<div><span><i style="background:${item.color}"></i>${item.label}</span><b>${text}</b></div>`
  }).join('')
  const models = rankedModels.value[index].map(item =>
    `<div><span>${format.encodeHTML(item.name)}</span><b>${percent(metricShare(item.total, total, trendMetric.value))}</b></div>`
  ).join('')
  return `<div class="trend-tip"><div class="muted">${date}${coverage}</div>
    <div><b>${total.tokens.toLocaleString(locale.value)} Tokens</b><b>${summaryMoney(total)}</b></div><hr>
    ${rows}<div>${t('缓存命中率')}<b>${percent(total.hitRate)}</b></div>${models ? '<hr>' + models : ''}</div>`
}

// Keep the current hour's bar and hover area inside the elapsed part of the day.
function todayTrend() {
  const hours = buckets.value.length
  const elapsed = (props.now - props.range.from) / 3600
  const spans = visibleBuckets.value.map((_, index) => [index, Math.min(index + 1, elapsed)] as const)
  const series = legend.value.map((item, i): CustomSeriesOption => ({
    name: item.label, type: 'custom', itemStyle: { color: item.color }, encode: { x: [0, 1], y: [2, 3] },
    data: spans.map(([left, right], index) => {
      const row = values.value[index]
      const base = row.slice(0, i).reduce<number>((sum, n) => sum + (n ?? 0), 0)
      return [left, right, base, base + (row[i] ?? 0)]
    }),
    renderItem: (_, api) => {
      const [left, bottom] = api.coord([api.value(0), api.value(2)])
      const [right, top] = api.coord([api.value(1), api.value(3)])
      if (bottom === top) return
      const width = Math.min(44, (right! - left!) * .68)
      return { type: 'rect', shape: { x: (left! + right! - width) / 2, y: top!, width, height: bottom! - top! }, style: { fill: item.color } }
    },
    ...(i === 0 && {
      markArea: { label: { show: false }, emphasis: { disabled: true }, itemStyle: { color: 'transparent' }, data: spans.map(([start, end]) => [{ xAxis: start }, { xAxis: end }]) },
      markLine: { silent: true, symbol: 'none', precision: -1, label: { formatter: t('现在'), position: 'end', fontSize: 11 }, lineStyle: { color: '#888', width: 1, type: 'dashed' }, data: [{ xAxis: elapsed }] },
    }),
  }))
  return {
    xAxis: { type: 'value', min: 0, max: hours, interval: 1, axisTick: { show: false }, axisLine: { show: false }, splitLine: { show: false },
      axisLabel: { fontSize: 11, hideOverlap: true, formatter: (hour: number) => hour === hours && locale.value === 'zh-CN' ? '24:00' : hourLabel(props.range.from + hour * 3600) } },
    series,
    rates: spans.map(([left, right], i) => [(left + right) / 2, buckets.value[i].total.hitRate]),
  }
}
function hourLabel(seconds: number) {
  return new Date(seconds * 1000).toLocaleTimeString(locale.value, { hourCycle: 'h23', hour: '2-digit', minute: '2-digit' })
}
function periodTrend() {
  const acrossDays = props.byHour && dayKey(new Date(props.range.from * 1000)) !== dayKey(new Date((props.range.to - .001) * 1000))
  const labels = buckets.value.map(({ key }) => {
    if (props.byHour) return acrossDays ? dateText(Number(key)) : hourLabel(Number(key))
    return new Date(`${key}T00:00:00`).toLocaleDateString(locale.value, { month: 'numeric', day: 'numeric' })
  })
  return {
    xAxis: { type: 'category', data: labels, axisLine: { show: false }, axisTick: { show: false }, axisLabel: { fontSize: 11, hideOverlap: true, margin: 10 } },
    series: legend.value.map((item, i) => ({
      type: 'bar', name: item.label, stack: 'usage', barMaxWidth: 44, barCategoryGap: '32%', itemStyle: { color: item.color },
      data: values.value.map(row => row[i] && !row.slice(i + 1).some(Boolean)
        ? { value: row[i], itemStyle: { borderRadius: [3, 3, 0, 0] } } : row[i]),
    })),
    rates: buckets.value.map(bucket => bucket.total.hitRate),
  }
}
const trend = computed<EChartsCoreOption>(() => {
  const today = props.period === 'today'
  const { xAxis, series, rates } = today ? todayTrend() : periodTrend()
  const line = dark.value ? '#f4f4f6' : '#292c34'
  const background = dark.value ? '#202125' : '#fff'
  return {
    grid: { top: today ? 26 : 14, bottom: 26, left: 56, right: showRate.value ? 43 : 16 },
    tooltip: { trigger: today ? 'item' : 'axis', renderMode: 'html', appendTo: 'body', backgroundColor: background,
      borderColor: dark.value ? '#424650' : '#dedfe2', borderWidth: 1, transitionDuration: 0, hideDelay: 0, padding: [10, 12],
      axisPointer: { type: 'shadow', shadowStyle: { color: '#8888881c' } }, formatter: trendTooltip },
    xAxis,
    yAxis: [
      { type: 'value', min: 0, splitNumber: 4, axisLabel: { fontSize: 11, formatter: (n: number) => trendMetric.value === 'tokens' ? shortTokens(n) : '$' + n },
        splitLine: { lineStyle: { color: '#88888832', type: 'dashed' } } },
      { type: 'value', show: showRate.value, min: 0, max: 1, interval: .25, axisLabel: { fontSize: 10, formatter: (n: number) => Math.round(n * 100) + '%' }, splitLine: { show: false } },
    ],
    series: [...series, ...(showRate.value ? [{
      type: 'line', yAxisIndex: 1, name: t('缓存命中率'), symbol: 'circle', symbolSize: 5, showSymbol: rates.length <= 31, showAllSymbol: true,
      lineStyle: { color: line, width: 1.7 }, itemStyle: { color: line, borderColor: background, borderWidth: 1.2 }, data: rates,
    }] : [])],
  }
})
function openTrendRecords(index: number) {
  const bucket = buckets.value[index]
  if (bucket && bucket.from < bucket.to) emit('select', bucket.from, bucket.to)
}
</script>

<template>
  <UsageSummary :total :previous :costs="costs?.total" :cost-error="costError" />
  <section class="surface chart-section">
    <div class="section-heading">
      <h2><ChartColumn />{{ t('用量趋势') }}</h2>
      <div class="heading-actions">
        <SlidingSelection v-slot="{ highlight }" :selection="trendMetric" class="segmented" role="group" :aria-label="t('趋势指标')">
          <component :is="highlight ? 'span' : 'label'" v-for="item in [{ value: 'tokens', label: 'Tokens' }, { value: 'cost', label: t('费用') }]" :key="item.value" class="segment-option" :data-selected="trendMetric === item.value">
            <input v-if="!highlight" v-model="trendMetric" class="sr-only" type="radio" name="trend-metric" :value="item.value" />{{ item.label }}
          </component>
        </SlidingSelection>
        <SlidingSelection v-slot="{ highlight }" :selection="stackBy" class="segmented" role="group" :aria-label="t('趋势分组')">
          <component :is="highlight ? 'span' : 'label'" v-for="item in [{ value: 'service', label: t('按服务') }, { value: 'category', label: t('按分类') }]" :key="item.value" class="segment-option" :data-selected="stackBy === item.value">
            <input v-if="!highlight" v-model="stackBy" class="sr-only" type="radio" name="trend-group" :value="item.value" />{{ item.label }}
          </component>
        </SlidingSelection>
      </div>
    </div>
    <div v-if="trendMetric === 'cost' && !total.priced" class="empty-state chart-empty">{{ t('此时间范围的记录尚未定价') }}</div>
    <div v-else-if="needsCosts && !costs" class="empty-state chart-empty">{{ costError ? t('分项费用读取失败') : t('正在读取费用明细…') }}</div>
    <template v-else>
      <div class="series-key">
        <span v-for="item in legend" :key="item.kind"><i :style="{ background: item.color }" />{{ item.label }}</span>
        <button type="button" :aria-pressed="showRate" :disabled="!hasRate" @click="showHit = !showHit"><ChartLine :size="14" />{{ t('缓存命中率') }}</button>
        <span>{{ byHour ? t('每小时') : t('每日') }}</span>
      </div>
      <Chart :option="trend" :label="t('{metric}趋势 · {group} · {period}，点击查看该时段记录', { metric: trendMetric === 'tokens' ? 'Tokens' : t('已定价费用'), group: stackBy === 'service' ? t('按服务') : t('按分类'), period: byHour ? t('每小时') : t('每日') })"
        :height="168" :animations :item-count="visibleBuckets.length" @select="openTrendRecords" />
    </template>
  </section>
</template>

<style scoped>
.chart-section { padding: 14px 16px 9px; }
.section-heading { margin-bottom: 8px; }
.series-key, .series-key span, .series-key button { display: flex; align-items: center; gap: 6px; }
.series-key { gap: 16px; color: var(--muted); font-size: 11px; margin-bottom: 2px; line-height: 20px; flex-wrap: wrap; }
.series-key i { width: 9px; height: 9px; border-radius: 2px; }
.series-key button { border-radius: 4px; }
.series-key button[aria-pressed=false] { text-decoration: line-through; }
.series-key button[aria-pressed=true] svg, .series-key button:hover:enabled { color: var(--foreground); }
.series-key > :last-child { margin-left: auto; }
</style>

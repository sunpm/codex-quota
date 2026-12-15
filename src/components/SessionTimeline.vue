<script setup lang="ts">
import { computed, ref, useTemplateRef } from 'vue'
import { usePreferredDark } from '@vueuse/core'
import { ChevronLeft, ChevronRight, ListTree } from '@lucide/vue'
import type { EChartsCoreOption } from 'echarts/core'
import { locale, t } from '@/lib/i18n'
import { cacheHitRate, dateText, knownTokens, modelName, money, outputSpeed, percent, reportedTokenCount, shortTokens, tokenCount } from '@/lib/usage'
import type { AppSnapshot, SessionTokenKind, UsageRecord } from '@/types'
import { Button } from '@/components/ui/button'
import Chart, { chartTooltip } from './Chart.vue'
import SlidingSelection from './SlidingSelection.vue'
import UsageRecordDialog from './UsageRecordDialog.vue'

const props = defineProps<{
  records: UsageRecord[]
  index: number
  parts: readonly { kind: SessionTokenKind; label: string; color: string }[]
  state: AppSnapshot
}>()
const emit = defineEmits<{ select: [index: number] }>()
const dark = usePreferredDark()
const costOpen = ref(false)
const costButton = useTemplateRef<HTMLButtonElement>('costButton')
const record = computed(() => props.records[props.index])
const metrics = computed(() => [
  { key: 'duration', label: t('耗时'), unit: 's', values: props.records.map(row => row.estimatedDuration ?? null) },
  { key: 'speed', label: t('吞吐率'), unit: 'tok/s', values: props.records.map(outputSpeed) },
  { key: 'hit', label: t('缓存命中率'), unit: '%', values: props.records.map(row => knownTokens(row) ? cacheHitRate(row.tokens) : null) },
])
const choice = ref('duration')
const active = computed(() => metrics.value.find(metric => metric.key === choice.value)!)
function metricText(key: string, value: number | null) {
  if (value === null) return '—'
  if (key === 'hit') return percent(value)
  return '≈' + value.toFixed(1) + (key === 'speed' ? ' tok/s' : ' s')
}

const trend = computed<EChartsCoreOption>(() => {
  const metric = active.value
  const line = dark.value ? '#f4f4f6' : '#292c34'
  const halo = dark.value ? '#22242a' : '#ffffff'
  const hasLine = metric.values.some(value => value !== null)
  return {
    grid: { left: 52, right: hasLine ? 54 : 12, top: 31, bottom: 26 },
    tooltip: { ...chartTooltip, trigger: 'axis', confine: true },
    xAxis: { type: 'category', data: props.records.map((_, i) => String(i + 1)), axisTick: { show: false } },
    yAxis: [
      { type: 'value', name: 'Tokens', min: 0, splitNumber: 4, axisLabel: { formatter: shortTokens }, splitLine: { lineStyle: { color: '#88888838' } } },
      { type: 'value', show: hasLine, name: metric.unit, min: 0, max: metric.key === 'hit' ? 1 : undefined,
        splitNumber: 4, splitLine: { show: false }, axisLabel: { formatter: (n: number) => metric.key === 'hit' ? Math.round(n * 100) + '%' : n } },
    ],
    series: [
      ...props.parts.map(part => ({
        type: 'bar', name: part.label, stack: 'tokens', barMaxWidth: 54, barCategoryGap: '12%',
        itemStyle: { color: part.color },
        tooltip: { valueFormatter: (value: number | null) => value?.toLocaleString(locale.value) ?? '—' },
        data: props.records.map(row => reportedTokenCount(row, part.kind)),
      })),
      {
        type: 'line', name: metric.label, yAxisIndex: 1, data: metric.values, showAllSymbol: true,
        symbol: 'circle', symbolSize: (_: number, params: { dataIndex: number }) => params.dataIndex === props.index ? 8 : props.records.length < 40 ? 4 : 0,
        itemStyle: { color: line, borderWidth: 1.5, borderColor: halo },
        lineStyle: { color: line, width: 2, shadowColor: halo, shadowBlur: 2 },
        tooltip: { valueFormatter: (v: number | null) => metricText(metric.key, v) },
        markLine: { silent: true, symbol: 'none', label: { show: false }, lineStyle: { color: line, type: 'dashed' }, data: [{ xAxis: props.index }] },
      },
    ],
  }
})
</script>

<template>
  <section class="surface timeline">
    <header>
      <h2><ListTree />{{ t('用量时间线') }}</h2>
      <SlidingSelection v-slot="{ highlight }" :selection="choice" class="segmented" role="group" :aria-label="t('趋势指标')">
        <component :is="highlight ? 'span' : 'label'" v-for="metric in metrics" :key="metric.key" class="segment-option" :data-selected="choice === metric.key">
          <input v-if="!highlight" v-model="choice" class="sr-only" type="radio" name="session-metric" :value="metric.key" />{{ metric.label }}
        </component>
      </SlidingSelection>
    </header>
    <Chart :option="trend" :label="t('用量时间线') + ' · Tokens / ' + active.label" :animations="false" @select="emit('select', $event)" />
    <div class="selected-record" @keydown.left.prevent="index > 0 && emit('select', index - 1)" @keydown.right.prevent="index + 1 < records.length && emit('select', index + 1)">
      <div class="record-heading">
        <Button size="icon-xs" variant="outline" :disabled="index === 0" :aria-label="t('上一条记录')" @click="emit('select', index - 1)"><ChevronLeft /></Button>
        <strong aria-live="polite">{{ t('第 {index} 条记录', { index: index + 1 }) }}</strong>
        <Button size="icon-xs" variant="outline" :disabled="index + 1 === records.length" :aria-label="t('下一条记录')" @click="emit('select', index + 1)"><ChevronRight /></Button>
        <span class="muted">{{ modelName(record.model) }} · {{ dateText(record.date, true) }}</span>
      </div>
      <div class="record-readings">
        <span>{{ knownTokens(record) ? t('总用量') : t('已知用量') }} <strong>{{ tokenCount(record).toLocaleString(locale) }}</strong></span>
        <span>{{ t('输出') }} <strong>{{ reportedTokenCount(record, 'output')?.toLocaleString(locale) ?? '—' }}</strong></span>
        <span v-for="metric in metrics" :key="metric.key">{{ metric.label }} <strong>{{ metricText(metric.key, metric.values[index]) }}</strong></span>
      </div>
      <button ref="costButton" class="record-cost" @click="costOpen = true">{{ t('费用明细') }} <strong>{{ money(record.cost) }}</strong><ChevronRight :size="14" /></button>
    </div>
    <UsageRecordDialog v-if="costOpen" :record :state @close="costOpen = false" @restore-focus="costButton?.focus()" />
  </section>
</template>

<style scoped>
.selected-record { border-top: 1px solid var(--border); margin-top: 10px; padding-top: 12px; }
.record-heading, .record-readings, .record-cost { display: flex; flex-wrap: wrap; align-items: center; gap: 7px; }
.record-heading span { margin-left: auto; font-size: 12px; overflow-wrap: anywhere; }
.record-readings { margin: 10px 0 8px; font-size: 12px; }
.record-readings span { padding: 4px 8px; border-radius: 5px; background: var(--secondary); color: var(--muted); }
.record-readings strong { color: var(--foreground); font-weight: 500; }
.record-cost { min-height: 26px; border-radius: 4px; }
.record-cost:hover { color: var(--primary); }
</style>

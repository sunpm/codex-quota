<script setup lang="ts">
import { computed, ref } from 'vue'
import { quotaErrorText, locale, t } from '@/lib/i18n'
import { ChevronRight, RefreshCw } from '@lucide/vue'
import { TooltipContent, TooltipPortal, TooltipProvider, TooltipRoot, TooltipTrigger } from 'reka-ui'
import { execute } from '@/lib/app'
import { Button } from '@/components/ui/button'
import type { EChartsCoreOption } from 'echarts/core'
import type { AppSnapshot, ChartTimeHover, QuotaSeries } from '@/types'
import { dailyQuotaUsage, dateText, quotaLabel, startOfDay } from '@/lib/usage'
import { openChartRecords, quotaService } from '@/lib/usage-filters'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import Chart from './Chart.vue'
import AntigravityPanel from './AntigravityPanel.vue'
import AnnouncementPanel from './AnnouncementPanel.vue'
import SlidingSelection from './SlidingSelection.vue'
import DeadlineCountdown from './DeadlineCountdown.vue'
import AnimatedNumber from './AnimatedNumber.vue'
import antigravityIcon from '@/assets/antigravity.svg?url'

const props = defineProps<{ state: AppSnapshot; now: number }>()
const emit = defineEmits<{ navigate: [page: 'details'] }>()
const refreshPending = ref(false)
const refreshing = computed(() => refreshPending.value || props.state.quota.refreshing)
async function refresh() {
  refreshPending.value = true
  await execute('refresh_codex')
  refreshPending.value = false
}
const services = [{ id: 'codex', name: 'Codex' }, { id: 'antigravity', name: 'Antigravity' }] as const
const period = defineModel<number>('period', { required: true })
const showCodex = computed(() => quotaService.value === 'all' || quotaService.value === 'codex')
const showAntigravity = computed(() => quotaService.value === 'antigravity' || (quotaService.value === 'all' && Boolean(props.state.antigravity.groups.length)))
const availableCredits = computed(() => (props.state.quota.resetCredits?.credits ?? []).filter(credit => credit.status === 'available' && credit.resetType === 'codexRateLimits').sort((a, b) => (a.expiresAt ?? Infinity) - (b.expiresAt ?? Infinity)))
function deadlineTone(deadline: number | null) {
  if (deadline === null) return undefined
  const remaining = deadline - props.now
  return remaining > 86400 ? 'normal' : remaining > 21600 ? 'warning' : remaining > 3600 ? 'urgent' : 'critical'
}
const tone = (used: number) => used >= 100 ? 'exhausted' : used >= 80 ? 'warning' : 'normal'
const midnight = computed(() => startOfDay(new Date(props.now * 1000)).getTime() / 1000)
const dailyUsage = computed(() => Object.fromEntries(Object.entries(props.state.quota.history)
  .map(([id, series]) => [id, dailyQuotaUsage(series, midnight.value)])))
const quotaWindows = computed(() => props.state.quota.windows.map(window => {
  const { durationMinutes, resetsAt } = window
  const sampledAt = props.state.quota.lastSuccess
  let cycle = null
  if (props.state.settings.monitoringEnabled && props.state.quota.error === null && window.bucket === 'codex'
    && (durationMinutes === 300 || durationMinutes === 10080) && resetsAt !== null && resetsAt > props.now && sampledAt !== null) {
    const from = resetsAt - durationMinutes * 60
    if (from < sampledAt && sampledAt < resetsAt) cycle = { from, to: sampledAt }
  }
  let pace = null
  if (durationMinutes === 10080 && resetsAt !== null && sampledAt !== null) {
    const remaining = (resetsAt - sampledAt) / (durationMinutes * 60) * 100
    if (remaining > 0 && remaining <= 100) {
      const expectedRemaining = Math.round(remaining)
      const elapsed = 100 - expectedRemaining
      const used = Math.round(window.usedPercent)
      const message = used > elapsed ? '额度用得较快。本周期已过 {elapsed}%，周额度已用 {used}%。'
        : used < elapsed ? '额度用得较慢。本周期已过 {elapsed}%，周额度已用 {used}%。'
        : '额度使用与时间进度基本持平。本周期已过 {elapsed}%，周额度已用 {used}%。'
      pace = { remaining, label: t('均匀应剩 {percent}%', { percent: expectedRemaining }), comparison: t(message, { elapsed, used }) }
    }
  }
  return { window, pace, cycle }
}))
const chartEnd = computed(() => Math.max(Math.floor(props.now / 60) * 60, props.state.quota.lastSuccess ?? 0))
const chartStart = computed(() => chartEnd.value - period.value * 3600)
const visiblePoints = (series: QuotaSeries) => series.points.filter(point => point.date >= chartStart.value && point.date <= chartEnd.value)
const hovered = ref<Record<string, { date: number; used: number | null } | null>>({})
function inspectSample(series: QuotaSeries, hover: ChartTimeHover | null) {
  if (!hover) { hovered.value[series.window.id] = null; return }
  const date = hover.timestamp / 1000
  let closest: QuotaSeries['points'][number] | undefined
  for (const point of visiblePoints(series)) {
    if (!closest || Math.abs(point.date - date) < Math.abs(closest.date - date)) closest = point
  }
  // Match the native chart's 12-pixel hit area; a gap must not borrow a distant reading.
  const sample = closest && Math.abs(closest.date - date) * 1000 <= hover.tolerance ? closest : null
  hovered.value[series.window.id] = { date: sample?.date ?? date, used: sample?.usedPercent ?? null }
}
const axisDate = computed(() => new Intl.DateTimeFormat(locale.value, { month: '2-digit', day: '2-digit', ...(period.value === 24 ? { hour: '2-digit', minute: '2-digit', hourCycle: 'h23' } as const : {}) }))
function trend(series: QuotaSeries, points: QuotaSeries['points']): EChartsCoreOption {
  const segments = [...new Set(points.map(point => point.segment))]
  return {
    grid: { left: 42, right: 12, top: 14, bottom: 28 },
    tooltip: { trigger: 'axis', showContent: false, axisPointer: { type: 'line', snap: false } },
    xAxis: {
      type: 'time', min: chartStart.value * 1000, max: chartEnd.value * 1000,
      axisPointer: { triggerEmphasis: false }, axisTick: { show: false }, axisLine: { show: false },
      axisLabel: { hideOverlap: true, showMinLabel: false, showMaxLabel: false, formatter: axisDate.value.format },
    },
    yAxis: { type: 'value', min: 0, max: 100, interval: 50, axisLabel: { formatter: '{value}%' }, splitLine: { lineStyle: { color: '#88888820' } } },
    visualMap: {
      type: 'piecewise', show: false, dimension: 1,
      pieces: [{ lt: 80, color: '#647d93' }, { gte: 80, lt: 100, color: '#b87530' }, { gte: 100, color: '#c33f53' }],
    },
    series: segments.map(segment => ({ name: quotaLabel(series.window.durationMinutes, series.window.label), type: 'line', triggerEvent: 'line', symbol: 'circle', symbolSize: 4, showSymbol: true, connectNulls: false, lineStyle: { width: 2 }, data: points.filter(point => point.segment === segment).map(point => [point.date * 1000, point.usedPercent]) })),
  }
}
const intervalDate = computed(() => new Intl.DateTimeFormat(locale.value, { month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit', second: '2-digit', hourCycle: 'h23' }))
interface UsageInterval { from: number; to: number; label: string }
const history = computed(() => Object.values(props.state.quota.history))
const quotaCharts = computed(() => history.value.flatMap(series => {
  const points = visiblePoints(series)
  const latest = points.at(-1)
  if (!latest) return []
  const intervals: UsageInterval[] = []
  for (let i = 1; i < points.length; i++) {
    const before = points[i - 1]!, after = points[i]!
    if (before.segment === after.segment && before.date < after.date && before.usedPercent < after.usedPercent) {
      intervals.push({ from: before.date, to: after.date, label: intervalDate.value.formatRange(before.date * 1000, after.date * 1000) })
    }
  }
  return [{ series, option: trend(series, points), latest, intervals: intervals.reverse() }]
}))
function showUsageAt(intervals: UsageInterval[], timeMs: number) {
  const interval = intervals.find(range => range.from * 1000 < timeMs && timeMs <= range.to * 1000)
  if (interval) showQuotaRecords(interval, 'quota')
}
function showQuotaRecords(range: { from: number; to: number }, source: 'quota' | 'quota-cycle') {
  openChartRecords(range.from, range.to, source)
  emit('navigate', 'details')
}
</script>

<template>
  <div class="quota-page">
    <div class="quota-toolbar">
      <SlidingSelection v-slot="{ highlight }" :selection="quotaService" class="segmented service-filter" role="group" :aria-label="t('服务筛选')">
        <component :is="highlight ? 'span' : 'label'" class="segment-option" :data-selected="quotaService === 'all'">
          <input v-if="!highlight" v-model="quotaService" class="sr-only" type="radio" name="quota-service" value="all" :aria-label="t('全部服务')" />{{ t('全部') }}
        </component>
        <component :is="highlight ? 'span' : 'label'" v-for="service in services" :key="service.id" class="segment-option service-option" :data-selected="quotaService === service.id" :title="service.name">
          <input v-if="!highlight" v-model="quotaService" class="sr-only" type="radio" name="quota-service" :value="service.id" :aria-label="service.name" />
          <span v-if="service.id === 'codex'" class="service-icon codex-icon" aria-hidden="true" />
          <img v-else class="service-icon" :src="antigravityIcon" alt="" aria-hidden="true" />
        </component>
      </SlidingSelection>
    </div>

    <template v-if="showCodex">
      <div v-if="!state.settings.monitoringEnabled" class="notice">{{ t('Codex 监测已关闭，可在设置中开启。') }}</div>
      <div v-if="state.quota.error" class="notice warning" role="status">{{ quotaErrorText(state.quota.error, state.quota.retrySeconds) }}<span v-if="state.quota.lastSuccess !== null"> {{ t('上次读数已过期。') }}</span></div>
      <section class="surface quota-surface">
        <div class="section-heading">
          <div class="service-title-group">
            <span class="service-icon codex-icon" aria-hidden="true" />
            <h2>Codex</h2>
          </div>
          <div class="setting-actions"><span v-if="state.quota.windows.length" class="muted">{{ t('剩余') }}</span><Button variant="outline" size="sm" :disabled="!state.settings.monitoringEnabled || refreshing" @click="refresh"><RefreshCw :size="14" :class="{ spinning: refreshing }" />{{ refreshing ? t('读取中…') : t('刷新') }}</Button></div>
        </div>
        <div v-if="!state.quota.windows.length && !state.quota.individualLimit && !state.quota.credits && !state.quota.resetCredits" class="empty-state">{{ refreshing ? t('正在读取 Codex 额度…') : state.settings.monitoringEnabled ? t('尚无可用额度数据，请确认 Codex 已登录。') : t('暂无额度数据') }}</div>
        <div v-if="state.quota.windows.length" class="quota-windows-grid">
          <div v-for="{ window, pace, cycle } in quotaWindows" :key="window.id" class="quota-window" :class="tone(window.usedPercent)">
            <div class="quota-label-row">
              <div>
                <div class="quota-window-title">
                  <h3 :id="`quota-window-${window.id}`">{{ quotaLabel(window.durationMinutes, window.label) }}</h3>
                  <span class="quota-daily-usage" :title="t('按本地日期累计该窗口的额度消耗。采样不全时显示已确认的下限，无法确定时显示 —。')">{{ t('今日已用 {used}', { used: dailyUsage[window.id] ?? '—' }) }}</span>
                </div>
                <small v-if="window.bucket !== 'codex'">{{ window.name }}</small>
              </div>
              <strong><AnimatedNumber :value="Math.floor(100 - window.usedPercent)" suffix="%" /></strong>
            </div>
            <div class="quota-track" :class="{ 'weekly-quota-track': pace }">
              <div aria-hidden="true" :style="{ width: `${100 - window.usedPercent}%` }" />
              <TooltipProvider v-if="pace" :delay-duration="200"><TooltipRoot>
                <TooltipTrigger as-child>
                  <span class="quota-pace" role="img" tabindex="0" :aria-label="t('周额度{pace}', { pace: pace.label })" :style="{ '--pace': `${pace.remaining}%` }">
                    <span class="quota-pace-label">{{ pace.label }}</span>
                  </span>
                </TooltipTrigger>
                <TooltipPortal><TooltipContent class="source-info-tooltip" side="top" :side-offset="3">{{ pace.comparison }}</TooltipContent></TooltipPortal>
              </TooltipRoot></TooltipProvider>
            </div>
            <div class="quota-time-row">
              <DeadlineCountdown :resets-at="window.resetsAt" :now="now" :data-tone="deadlineTone(window.resetsAt)" />
              <span v-if="window.resetsAt" class="muted">{{ t('重置 · {date}', { date: dateText(window.resetsAt) }) }}</span>
            </div>
            <Button v-if="cycle" variant="ghost" size="xs" class="mt-1" :aria-describedby="`quota-window-${window.id}`" @click="showQuotaRecords(cycle, 'quota-cycle')">
              {{ t('查看本周期本机用量') }}<ChevronRight aria-hidden="true" />
            </Button>
          </div>
        </div>
        <div v-if="state.quota.individualLimit" class="credits section-heading">
          <h3>{{ t('个人支出限额') }}</h3>
          <span class="credit-expiry"><strong>{{ t('剩余 {percent}%', { percent: state.quota.individualLimit.remainingPercent }) }}</strong><span v-if="state.quota.individualLimit.resetsAt !== null" class="muted">{{ t('重置 · {date}', { date: dateText(state.quota.individualLimit.resetsAt) }) }}</span></span>
        </div>
        <div v-if="state.quota.credits" class="credits section-heading">
          <h3>{{ t('Credits 余额') }}</h3>
          <span class="tabular-nums">{{ state.quota.credits.kind === 'unlimited' ? t('不限量') : state.quota.credits.balance }}</span>
        </div>
        <div v-if="state.quota.resetCredits" class="credits">
          <div class="section-heading"><h3>{{ t('重置卡') }}</h3><span>{{ t('{count} 张可用', { count: state.quota.resetCredits.availableCount }) }}</span></div>
          <div v-for="(credit, index) in availableCredits" :key="credit.id" class="credit-row">
            <span>{{ t('重置卡 {number}', { number: index + 1 }) }}<template v-if="credit.expiresAt != null && credit.expiresAt <= now"> · {{ t('已到期') }}</template></span>
            <span class="credit-expiry"><DeadlineCountdown v-if="credit.expiresAt != null && credit.expiresAt > now" :resets-at="credit.expiresAt" :now="now" :data-tone="deadlineTone(credit.expiresAt)" /><span v-if="credit.expiresAt != null" class="muted">{{ t('到期 · {date}', { date: dateText(credit.expiresAt) }) }}</span><span v-else class="muted">{{ t('到期时间未知') }}</span></span>
          </div>
          <p v-if="availableCredits.length < state.quota.resetCredits.availableCount" class="muted">{{ t('到期明细不完整') }}</p>
        </div>
        <div v-if="state.quota.lastSuccess !== null" class="quota-updated muted">{{ t('上次读取 · {date}', { date: dateText(state.quota.lastSuccess, true) }) }}</div>
        <div v-if="state.quota.windows.length || history.length || !state.quota.individualLimit" class="quota-trends">
          <div class="section-heading">
            <h3>{{ t('Codex 额度消耗趋势') }}</h3>
            <SlidingSelection v-slot="{ highlight }" :selection="period" class="segmented equal-options" role="group" :aria-label="t('额度趋势时间范围')">
              <component :is="highlight ? 'span' : 'label'" class="segment-option" :data-selected="period === 24"><input v-if="!highlight" v-model="period" class="sr-only" type="radio" name="quota-period" :value="24" /> {{ t('24 小时') }}</component>
              <component :is="highlight ? 'span' : 'label'" class="segment-option" :data-selected="period === 168"><input v-if="!highlight" v-model="period" class="sr-only" type="radio" name="quota-period" :value="168" /> {{ t('7 天') }}</component>
            </SlidingSelection>
          </div>
          <div v-if="!quotaCharts.length" class="empty-state chart-empty">{{ history.length ? t('所选时段无采样') : t('成功读取额度后开始积累趋势') }}</div>
          <div v-for="{ series, option, latest, intervals } in quotaCharts" :key="series.window.id" class="quota-chart">
            <div class="quota-chart-heading">
              <span>{{ quotaLabel(series.window.durationMinutes, series.window.label) }}</span>
              <span v-if="hovered[series.window.id]">{{ dateText(hovered[series.window.id]!.date) }} · {{ hovered[series.window.id]!.used === null ? t('无采样') : t('已用 {percent}%', { percent: hovered[series.window.id]!.used!.toLocaleString(locale, { maximumFractionDigits: 1 }) }) }}</span>
              <span v-else>{{ t('已用 {percent}%', { percent: latest.usedPercent.toLocaleString(locale, { maximumFractionDigits: 1 }) }) }}</span>
              <NativeSelect v-if="intervals.length" class="w-36" :aria-label="t('{window} 查看同期本机用量', { window: quotaLabel(series.window.durationMinutes, series.window.label) })" model-value="" @change="showUsageAt(intervals, Number(($event.target as HTMLSelectElement).value))">
                <NativeSelectOption value="" disabled>{{ t('查看同期本机用量') }}</NativeSelectOption>
                <NativeSelectOption v-for="interval in intervals" :key="interval.to" :value="interval.to * 1000">{{ interval.label }}</NativeSelectOption>
              </NativeSelect>
            </div>
            <Chart :option="option" time-hover @time-hover="inspectSample(series, $event)" @time-select="showUsageAt(intervals, $event)" :label="t('{window}已用百分比趋势，点击上升区段查看同期本机用量', { window: quotaLabel(series.window.durationMinutes, series.window.label) })" :height="120" :animations="state.settings.animations" />
          </div>
        </div>
      </section>
    </template>

    <AntigravityPanel v-if="showAntigravity" :state="state" :now="now" />

    <AnnouncementPanel
      v-if="quotaService === 'all'"
      service="all"
      :codex-feed="state.announcements"
      :antigravity-feed="state.antigravityAnnouncements"
      :now="now"
    />
    <AnnouncementPanel
      v-else-if="quotaService === 'codex'"
      service="Codex"
      :feed="state.announcements"
      :now="now"
    />
    <AnnouncementPanel
      v-else-if="quotaService === 'antigravity' && (state.settings.antigravityEnabled || state.antigravityAnnouncements.events.length)"
      service="Antigravity"
      :feed="state.antigravityAnnouncements"
      :now="now"
    />
  </div>
</template>

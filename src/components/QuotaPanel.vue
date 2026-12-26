<script setup lang="ts">
import { computed, ref } from 'vue'
import { quotaRefreshStatus, locale, t } from '@/lib/i18n'
import { ChartLine, ChevronDown, RefreshCw, Ticket } from '@lucide/vue'
import { CollapsibleContent, CollapsibleRoot, CollapsibleTrigger, TooltipContent, TooltipPortal, TooltipProvider, TooltipRoot, TooltipTrigger } from 'reka-ui'
import { execute } from '@/lib/app'
import { Button } from '@/components/ui/button'
import type { EChartsCoreOption } from 'echarts/core'
import type { AppSnapshot, ChartTimeHover, QuotaSeries, ServiceFilter } from '@/types'
import { availableResetCredits, dailyQuotaUsage, dateText, deadlineTone, nextCreditExpiry, quotaExpired, quotaLabel, shiftDay, startOfDay } from '@/lib/usage'
import { openChartRecords } from '@/lib/usage-filters'
import Chart from './Chart.vue'
import AntigravityPanel from './AntigravityPanel.vue'
import AnnouncementPanel from './AnnouncementPanel.vue'
import SlidingSelection from './SlidingSelection.vue'
import DeadlineCountdown from './DeadlineCountdown.vue'
import AnimatedNumber from './AnimatedNumber.vue'

const props = defineProps<{ state: AppSnapshot; now: number; selectedService: ServiceFilter }>()
const emit = defineEmits<{ navigate: [page: 'details'] }>()
const refreshPending = ref(false)
const refreshing = computed(() => refreshPending.value || props.state.quota.refreshing)
const refreshStatus = computed(() => quotaRefreshStatus(props.state.quota, props.now))
async function refresh() {
  refreshPending.value = true
  await execute('refresh_codex')
  refreshPending.value = false
}
const period = defineModel<number>('period', { required: true })
const showCodex = computed(() => props.selectedService === 'all' || props.selectedService === 'codex')
const showAntigravity = computed(() => props.selectedService === 'antigravity' || (props.selectedService === 'all' && Boolean(props.state.antigravity.groups.length)))
const availableCredits = computed(() => availableResetCredits(props.state.quota.resetCredits))
const expiry = computed(() => {
  const next = nextCreditExpiry(availableCredits.value, props.now)
  return next?.tone === 'normal' ? null : next
})
const tone = (used: number) => used >= 100 ? 'exhausted' : used >= 80 ? 'warning' : 'normal'
const midnight = computed(() => startOfDay(new Date(props.now * 1000)).getTime() / 1000)
const days = computed(() => {
  const today = new Date(midnight.value * 1000)
  const format = new Intl.DateTimeFormat(locale.value, { month: 'numeric', day: 'numeric' })
  const count = period.value === 168 ? 7 : 1
  return Array.from({ length: count }, (_, i) => {
    const date = shiftDay(today, i + 1 - count)
    return { start: date.getTime() / 1000, label: i === count - 1 ? t('今天') : format.format(date) }
  })
})
const dailyUsage = computed(() => Object.fromEntries(Object.entries(props.state.quota.history)
  .map(([id, series]) => [id, days.value.map((day, i) => dailyQuotaUsage(series, day.start, days.value[i + 1]?.start))])))
const quotaWindows = computed(() => props.state.quota.windows.map(window => {
  const { durationMinutes, resetsAt } = window
  const expired = quotaExpired(resetsAt, props.now)
  const sampledAt = props.state.quota.lastSuccess
  let pace = null
  if (!expired && durationMinutes === 10080 && resetsAt !== null && sampledAt !== null) {
    const remaining = (resetsAt - sampledAt) / (durationMinutes * 60) * 100
    if (remaining > 0 && remaining <= 100) {
      const expectedRemaining = Math.round(remaining)
      const elapsed = 100 - expectedRemaining
      const used = Math.round(window.usedPercent)
      const difference = used - elapsed
      const message = difference > 0 ? '本周期已过 {elapsed}%，周额度已用 {used}%，比均匀进度多用 {gap} 个百分点。'
        : difference < 0 ? '本周期已过 {elapsed}%，周额度已用 {used}%，比均匀进度少用 {gap} 个百分点。'
        : '本周期已过 {elapsed}%，周额度已用 {used}%，与均匀进度基本持平。'
      pace = {
        remaining,
        label: t('均匀应剩 {percent}%', { percent: expectedRemaining }),
        comparison: t(message, { elapsed, used, gap: Math.abs(difference) }),
      }
    }
  }
  return { window, pace, expired }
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
const axisDate = computed(() => new Intl.DateTimeFormat(locale.value, period.value === 24
  ? { hour: '2-digit', minute: '2-digit', hourCycle: 'h23' }
  : { month: 'numeric', day: 'numeric' }))
function trend(series: QuotaSeries, points: QuotaSeries['points']): EChartsCoreOption {
  const segments = [...new Set(points.map(point => point.segment))]
  const baseColor = '#647d93'
  return {
    grid: { left: 42, right: 12, top: 9, bottom: 23 },
    tooltip: { trigger: 'axis', showContent: false, axisPointer: { type: 'line', snap: false } },
    xAxis: {
      type: 'time', min: chartStart.value * 1000, max: chartEnd.value * 1000,
      axisPointer: { triggerEmphasis: false }, axisTick: { show: false }, axisLine: { show: false },
      axisLabel: { fontSize: 10, hideOverlap: true, showMinLabel: false, showMaxLabel: false, formatter: axisDate.value.format },
    },
    yAxis: { type: 'value', min: 0, max: 100, interval: 50, axisLabel: { fontSize: 10, formatter: '{value}%' }, splitLine: { lineStyle: { color: '#88888820' } } },
    visualMap: {
      type: 'piecewise', show: false, dimension: 1,
      pieces: [{ lt: 80, color: baseColor }, { gte: 80, lt: 100, color: '#b87530' }, { gte: 100, color: '#c33f53' }],
    },
    series: segments.map(segment => {
      const data = points.filter(point => point.segment === segment).map(point => [point.date * 1000, point.usedPercent])
      return {
        name: quotaLabel(series.window.durationMinutes, series.window.label), type: 'line', triggerEvent: 'line',
        symbol: 'circle', symbolSize: 4, showSymbol: data.length === 1,
        lineStyle: { width: 2 },
        areaStyle: {
          opacity: 0.4,
          color: {
            type: 'linear', x: 0, y: 0, x2: 0, y2: 1,
            colorStops: [{ offset: 0, color: baseColor }, { offset: 1, color: `${baseColor}00` }],
          },
        },
        data,
      }
    }),
  }
}
const history = computed(() => Object.values(props.state.quota.history))
const quotaCharts = computed(() => history.value.flatMap(series => {
  const points = visiblePoints(series)
  const latest = points.at(-1)
  if (!latest) return []
  return [{ series, option: trend(series, points), latest, points }]
}))
function showUsageAt(points: QuotaSeries['points'], timeMs: number) {
  const time = timeMs / 1000
  for (let i = 1; i < points.length; i++) {
    const before = points[i - 1]!, after = points[i]!
    if (before.date < time && time <= after.date && before.segment === after.segment && before.usedPercent < after.usedPercent) {
      openChartRecords(before.date, after.date, 'quota')
      emit('navigate', 'details')
      return
    }
  }
}
</script>

<template>
  <div class="quota-page">
    <template v-if="showCodex">
      <div v-if="refreshStatus.message" class="notice warning" role="status">{{ refreshStatus.message }}<span v-if="state.quota.lastSuccess !== null"> {{ t('上次读数已过期。') }}</span></div>
      <section class="surface quota-surface">
        <div class="section-heading">
          <div class="service-title-group">
            <span class="service-icon codex-icon" aria-hidden="true" />
            <h2>Codex</h2>
            <span v-if="state.quota.planType" class="brand-meta-tag">{{ state.quota.planType.toUpperCase() }}</span>
          </div>
          <div class="setting-actions">
            <span v-if="state.quota.lastSuccess !== null" class="muted">{{ t('上次读取 · {date}', { date: dateText(state.quota.lastSuccess, true) }) }}</span>
            <Button variant="outline" size="sm" :disabled="refreshing || refreshStatus.limited" @click="refresh"><RefreshCw :size="14" :class="{ spinning: refreshing }" />{{ refreshing ? t('读取中…') : t('刷新') }}</Button>
          </div>
        </div>
        <div v-if="!refreshStatus.message && !state.quota.windows.length && !state.quota.individualLimit && !state.quota.credits && !state.quota.resetCredits" class="empty-state">
          {{ refreshing ? t('正在读取 Codex 额度…') : state.quota.retry ? t('等待自动刷新') : t('尚无可用额度数据，请确认 Codex 已登录。') }}
        </div>
        <div v-if="state.quota.windows.length" class="quota-windows-grid">
          <div v-for="{ window, pace, expired } in quotaWindows" :key="window.id" class="quota-window" :class="expired ? 'expired' : tone(window.usedPercent)">
            <div class="quota-label-row">
              <div>
                <div class="quota-window-title">
                  <h3>{{ quotaLabel(window.durationMinutes, window.label) }}</h3>
                  <span class="quota-daily-usage" :title="t('按本地日期累计该窗口的额度消耗。采样不全时显示已确认的下限，无法确定时显示 —。')">{{ t('今日已用 {used}', { used: dailyUsage[window.id]?.at(-1) ?? '—' }) }}</span>
                </div>
                <small v-if="window.bucket !== 'codex'">{{ window.name }}</small>
              </div>
              <strong><small>{{ t('剩余') }}</small><AnimatedNumber :value="expired ? null : Math.floor(100 - window.usedPercent)" suffix="%" /></strong>
            </div>
            <div class="quota-track" :class="{ 'weekly-quota-track': pace }">
              <div aria-hidden="true" :style="{ width: `${100 - window.usedPercent}%` }" />
              <TooltipProvider v-if="pace" :delay-duration="200"><TooltipRoot>
                <TooltipTrigger as-child>
                  <span class="quota-pace" role="img" tabindex="0" :aria-label="t('周额度{pace}', { pace: pace.label })" :style="{ '--pace': `${pace.remaining}%` }">
                    <span class="quota-pace-label">{{ pace.label }}</span>
                  </span>
                </TooltipTrigger>
                <TooltipPortal>
                  <TooltipContent class="source-info-tooltip quota-pace-tooltip" side="top" :side-offset="3" :collision-padding="8" :aria-label="pace.comparison">
                    {{ pace.comparison }}
                  </TooltipContent>
                </TooltipPortal>
              </TooltipRoot></TooltipProvider>
            </div>
            <div class="quota-time-row">
              <DeadlineCountdown :resets-at="window.resetsAt" :now="now" :data-tone="expired ? undefined : deadlineTone(window.resetsAt, now)" />
              <span v-if="window.resetsAt" class="muted">{{ t('重置 · {date}', { date: dateText(window.resetsAt) }) }}</span>
            </div>
          </div>
        </div>
        <CollapsibleRoot v-if="state.quota.credits || state.quota.individualLimit || state.quota.resetCredits" v-slot="{ open }" default-open class="quota-account">
          <div class="account-line">
            <div v-if="state.quota.credits">
              <span>{{ t('Credits 余额') }}</span>
              <strong>{{ state.quota.credits.kind === 'unlimited' ? t('不限量') : state.quota.credits.balance }}</strong>
            </div>
            <div v-if="state.quota.individualLimit">
              <span>{{ t('个人支出限额') }}</span>
              <strong>{{ quotaExpired(state.quota.individualLimit.resetsAt, now) ? '—' : t('剩余 {percent}%', { percent: state.quota.individualLimit.remainingPercent }) }}</strong>
              <span v-if="state.quota.individualLimit.resetsAt !== null">{{ t('重置 · {date}', { date: dateText(state.quota.individualLimit.resetsAt) }) }}</span>
            </div>
            <TooltipProvider v-if="state.quota.resetCredits?.availableCount" :delay-duration="200"><TooltipRoot :disabled="!expiry">
              <TooltipTrigger as-child>
                <CollapsibleTrigger class="credit-toggle">
                  <span class="credit-toggle-label">
                    <Ticket :size="14" />{{ t('重置卡') }}<strong>{{ t('{count} 张可用', { count: state.quota.resetCredits.availableCount }) }}</strong>
                    <ChevronDown :size="14" :class="{ 'rotate-180': open }" />
                  </span>
                  <span v-if="!open && expiry" class="deadline-countdown" :data-tone="expiry.tone">{{ expiry.summary }}</span>
                </CollapsibleTrigger>
              </TooltipTrigger>
              <TooltipPortal v-if="expiry"><TooltipContent class="source-info-tooltip" side="top" :side-offset="3">{{ dateText(expiry.expiresAt, true) }}</TooltipContent></TooltipPortal>
            </TooltipRoot></TooltipProvider>
            <div v-else-if="state.quota.resetCredits">{{ t('重置卡') }}<strong>{{ t('{count} 张可用', { count: 0 }) }}</strong></div>
          </div>
          <CollapsibleContent v-if="state.quota.resetCredits?.availableCount" class="credit-list">
            <div v-for="(credit, index) in availableCredits" :key="credit.id" class="credit-row">
              <span>{{ t('重置卡 {number}', { number: index + 1 }) }}<template v-if="credit.expiresAt != null && credit.expiresAt <= now"> · {{ t('已到期') }}</template></span>
              <span class="credit-expiry"><DeadlineCountdown v-if="credit.expiresAt != null && credit.expiresAt > now" :resets-at="credit.expiresAt" :now="now" :data-tone="deadlineTone(credit.expiresAt, now)" /><span v-if="credit.expiresAt != null" class="muted">{{ t('到期 · {date}', { date: dateText(credit.expiresAt) }) }}</span><span v-else class="muted">{{ t('到期时间未知') }}</span></span>
            </div>
            <p v-if="availableCredits.length < state.quota.resetCredits.availableCount" class="muted">{{ t('到期明细不完整') }}</p>
          </CollapsibleContent>
        </CollapsibleRoot>
      </section>
      <section v-if="state.quota.windows.length || history.length" class="surface quota-trends">
        <div class="section-heading">
          <h2><ChartLine />{{ t('Codex 额度消耗趋势') }}</h2>
          <SlidingSelection v-slot="{ highlight }" :selection="period" class="segmented equal-options" role="group" :aria-label="t('额度趋势时间范围')">
            <component :is="highlight ? 'span' : 'label'" class="segment-option" :data-selected="period === 24"><input v-if="!highlight" v-model="period" class="sr-only" type="radio" name="quota-period" :value="24" /> {{ t('24 小时') }}</component>
            <component :is="highlight ? 'span' : 'label'" class="segment-option" :data-selected="period === 168"><input v-if="!highlight" v-model="period" class="sr-only" type="radio" name="quota-period" :value="168" /> {{ t('7 天') }}</component>
          </SlidingSelection>
        </div>
        <div v-if="!quotaCharts.length" class="empty-state chart-empty">{{ history.length ? t('所选时段无采样') : t('成功读取额度后开始积累趋势') }}</div>
        <div v-else class="history-grid">
          <div v-for="{ series, option, latest, points } in quotaCharts" :key="series.window.id" class="quota-chart">
            <div class="quota-chart-heading">
              <span>{{ quotaLabel(series.window.durationMinutes, series.window.label) }}</span>
              <span v-if="hovered[series.window.id]">{{ dateText(hovered[series.window.id]!.date) }} · {{ hovered[series.window.id]!.used === null ? t('无采样') : t('已用 {percent}%', { percent: hovered[series.window.id]!.used!.toLocaleString(locale, { maximumFractionDigits: 1 }) }) }}</span>
              <span v-else><template v-if="quotaExpired(series.window.resetsAt, now)">{{ dateText(latest.date) }} · </template>{{ t('已用 {percent}%', { percent: latest.usedPercent.toLocaleString(locale, { maximumFractionDigits: 1 }) }) }}</span>
            </div>
            <Chart :option="option" time-hover @time-hover="inspectSample(series, $event)" @time-select="showUsageAt(points, $event)" :label="t('{window}已用百分比趋势，点击上升区段查看同期本机用量', { window: quotaLabel(series.window.durationMinutes, series.window.label) })" :height="128" :animations="state.settings.animations" />
          </div>
        </div>
        <div v-if="period === 168 && quotaCharts.length" class="table-scroll quota-daily">
          <table :aria-label="t('每日消耗')">
            <thead><tr>
              <th scope="col">{{ t('每日消耗') }}</th>
              <th v-for="day in days" :key="day.start" scope="col" class="number">{{ day.label }}</th>
            </tr></thead>
            <tbody>
              <tr v-for="{ series: { window } } in quotaCharts" :key="window.id">
                <th scope="row"><template v-if="window.bucket !== 'codex'">{{ window.name }} · </template>{{ quotaLabel(window.durationMinutes, window.label) }}</th>
                <td v-for="(used, index) in dailyUsage[window.id]" :key="days[index].start" class="number">{{ used }}</td>
              </tr>
            </tbody>
          </table>
        </div>
      </section>
    </template>

    <AntigravityPanel v-if="showAntigravity" :state="state" :now="now" />

    <AnnouncementPanel
      v-if="selectedService === 'all'"
      service="all"
      :codex-feed="state.announcements"
      :antigravity-feed="state.antigravityAnnouncements"
      :now="now"
    />
    <AnnouncementPanel
      v-else-if="selectedService === 'codex'"
      service="Codex"
      :feed="state.announcements"
      :now="now"
    />
    <AnnouncementPanel
      v-else-if="selectedService === 'antigravity'"
      service="Antigravity"
      :feed="state.antigravityAnnouncements"
      :now="now"
    />
  </div>
</template>

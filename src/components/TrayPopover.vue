<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { ChevronLeft, ChevronUp, Moon, Pin, PinOff, RefreshCw, Settings, Sun } from '@lucide/vue'
import { execute, isDesktop, isPreview, syncUsageNow, usageSyncRows } from '@/lib/app'
import { locale, quotaErrorText, t } from '@/lib/i18n'
import { countdown, dayKey, quotaLabel, shiftDay, shortTokens, startOfDay, summarize, summaryMoney, usageDate, type UsageEntry } from '@/lib/usage'
import type { AppSnapshot, UsageService } from '@/types'
import AnimatedNumber from './AnimatedNumber.vue'
import antigravityIcon from '@/assets/antigravity.svg?url'

const props = defineProps<{ state: AppSnapshot; now: number }>()

const service = ref<UsageService>('codex')
const pinned = ref(false)
const activityMode = ref<'daily' | 'weekly' | 'total'>('daily')
const refreshPending = ref(false)
const hoveredCostDay = ref<number | null>(null)
const hoveredActivity = ref<{ label: string; detail: string } | null>(null)
const heatmapTrack = ref<HTMLElement | null>(null)
const previewTheme = ref<'dark' | 'light'>('dark')

const planLabels: Record<string, string> = {
  free: 'Free',
  go: 'Go',
  plus: 'Plus',
  pro: 'Pro',
  prolite: 'Pro Lite',
  team: 'Team',
  business: 'Business',
  enterprise: 'Enterprise',
  edu: 'Edu',
  edu_plus: 'Edu Plus',
  edu_pro: 'Edu Pro',
}

let unlistenPopover: (() => void) | undefined

type PopoverState = { service: UsageService; pinned: boolean }

function applyPopoverState(state: PopoverState) {
  service.value = state.service
  pinned.value = state.pinned
}

function applyPreviewTheme(mode: 'dark' | 'light') {
  previewTheme.value = mode
  document.documentElement.classList.toggle('dark', mode === 'dark')
}

function togglePreviewTheme() {
  applyPreviewTheme(previewTheme.value === 'dark' ? 'light' : 'dark')
}

function onKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape' && isDesktop) {
    event.preventDefault()
    void hidePopover()
  }
}

onMounted(async () => {
  if (!isDesktop && isPreview) {
    applyPreviewTheme(matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light')
  }
  window.addEventListener('keydown', onKeydown)
  if (isDesktop) {
    unlistenPopover = await listen<PopoverState>('popover-state', event => applyPopoverState(event.payload))
    applyPopoverState(await invoke<PopoverState>('get_popover_state'))
  }
  await nextTick()
  scrollActivityToEnd()
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeydown)
  unlistenPopover?.()
})

function scrollActivityToEnd() {
  if (heatmapTrack.value) {
    heatmapTrack.value.scrollLeft = heatmapTrack.value.scrollWidth
  }
}

watch(service, () => {
  hoveredCostDay.value = null
  hoveredActivity.value = null
})

watch(activityMode, () => {
  hoveredActivity.value = null
})

const services = [
  { id: 'codex', name: 'Codex' },
  { id: 'antigravity', name: 'Antigravity' },
] as const

const allDevices = computed(() => props.state.usageSync.enabled)
const sourceAvailable = computed(() => allDevices.value
  ? usageSyncRows.value.length > 0 || props.state.usageSync.lastSuccessAt !== null
  : props.state.usage.scannedAt !== null)

const serviceEntries = computed<UsageEntry[]>(() => {
  const raw: UsageEntry[] = allDevices.value ? usageSyncRows.value : props.state.usage.records
  return raw.filter(entry => entry.service === service.value && usageDate(entry) <= props.now)
})

const todayStart = computed(() => startOfDay(new Date(props.now * 1000)))
const summary1d = computed(() => {
  const from = props.now - 86400
  return summarize(serviceEntries.value.filter(entry => usageDate(entry) >= from))
})
const summary30d = computed(() => {
  const from = shiftDay(todayStart.value, -29).getTime() / 1000
  return summarize(serviceEntries.value.filter(entry => usageDate(entry) >= from))
})
const summaryTotal = computed(() => summarize(serviceEntries.value))

const codexPrimary = computed(() => {
  const windows = props.state.quota.windows
  const preferred = windows.find(w => w.durationMinutes === 10080) ?? windows[0]
  if (preferred) {
    const used = Math.round(preferred.usedPercent)
    const remaining = Math.max(0, Math.min(100, Math.floor(100 - preferred.usedPercent)))
    return {
      id: preferred.id,
      title: quotaLabel(preferred.durationMinutes, preferred.label),
      remaining,
      used,
      resetsAt: preferred.resetsAt,
    }
  }
  if (props.state.quota.individualLimit) {
    const remaining = Math.max(0, Math.min(100, Math.floor(props.state.quota.individualLimit.remainingPercent)))
    return {
      id: 'individual',
      title: t('个人支出限额'),
      remaining,
      used: 100 - remaining,
      resetsAt: props.state.quota.individualLimit.resetsAt,
    }
  }
  return null
})

const codexSecondary = computed(() => {
  const primaryId = codexPrimary.value?.id
  const secondary = props.state.quota.windows.find(w => w.durationMinutes === 300 && w.id !== primaryId)
    ?? props.state.quota.windows.find(w => w.id !== primaryId)
  if (!secondary) return null
  return {
    title: quotaLabel(secondary.durationMinutes, secondary.label),
    remaining: Math.max(0, Math.min(100, Math.floor(100 - secondary.usedPercent))),
    used: secondary.usedPercent,
    resetsAt: secondary.resetsAt,
  }
})

const planLabel = computed(() => {
  const raw = props.state.quota.planType?.trim()
  if (!raw) return '—'
  const key = raw.toLowerCase()
  return planLabels[key] ?? raw.replace(/_/g, ' ').replace(/\b\w/g, c => c.toUpperCase())
})

const creditsLabel = computed(() => {
  const credits = props.state.quota.credits
  if (!credits) return '—'
  return credits.kind === 'unlimited' ? t('不限量') : credits.balance
})

const resetCreditsLabel = computed(() => {
  const rc = props.state.quota.resetCredits
  if (!rc) return '—'
  return t('{count} 张', { count: rc.availableCount })
})

const agGroups = computed(() => props.state.antigravity.groups.map(group => ({
  name: props.state.settings.antigravitySource === 'ide' && group.name === 'IDE 本地快照' ? t('IDE 本地快照') : group.name,
  buckets: group.buckets.map(bucket => ({
    ...bucket,
    shortWindow: bucket.window === '5h' ? '5h' : bucket.window === 'weekly' ? (locale.value === 'en' ? '7d' : '周') : '',
  })),
})))

const agBuckets = computed(() => agGroups.value.flatMap(group =>
  group.buckets.map(bucket => ({
    ...bucket,
    groupName: group.name,
  })),
))

const agPrimary = computed(() => {
  const active = agBuckets.value.filter(b => !b.disabled && b.remainingPercent !== null)
  if (!active.length) return null
  const minBucket = active.reduce((lowest, current) =>
    (current.remainingPercent ?? 100) < (lowest.remainingPercent ?? 100) ? current : lowest)
  const remaining = Math.max(0, Math.min(100, Math.floor(minBucket.remainingPercent!)))
  return {
    title: t('最低剩余'),
    subtitle: minBucket.name,
    remaining,
    used: 100 - remaining,
    resetsAt: minBucket.resetsAt,
  }
})

const agSourceLabel = computed(() => ({
  ide: 'IDE',
  desktop: t('Antigravity 桌面 App'),
  cli: 'CLI',
}[props.state.settings.antigravitySource]))

const activeQuota = computed(() => service.value === 'codex' ? codexPrimary.value : agPrimary.value)

function quotaTone(usedPercent: number) {
  return usedPercent >= 100 ? 'exhausted' : usedPercent >= 80 ? 'warning' : 'normal'
}

function resetText(resetsAt: number | null) {
  const result = countdown(resetsAt, props.now)
  if (typeof result === 'string') return result
  if (!result.length) return ''
  const compact = result
    .map(part => `${part.padded ? String(part.value).padStart(2, '0') : part.value}${part.unit}`)
    .join(locale.value === 'en' ? ' ' : '')
  return t('{time}后重置', { time: compact })
}

const activeError = computed(() => {
  if (service.value === 'codex') {
    if (!props.state.settings.monitoringEnabled) return t('Codex 监测已关闭，可在设置中开启。')
    return props.state.quota.error ? quotaErrorText(props.state.quota.error, props.state.quota.retrySeconds) : null
  }
  if (!props.state.settings.antigravityEnabled) return t('Antigravity 监测已关闭，可在设置中开启。')
  return props.state.antigravity.error ? quotaErrorText(props.state.antigravity.error, props.state.antigravity.retrySeconds) : null
})

// 30-day bar chart
const costBars = computed(() => {
  const byDay = new Map<string, UsageEntry[]>()
  const firstDay = shiftDay(todayStart.value, -29)
  const fromSec = firstDay.getTime() / 1000
  for (const entry of serviceEntries.value) {
    if (usageDate(entry) < fromSec) continue
    const key = dayKey(new Date(usageDate(entry) * 1000))
    const list = byDay.get(key)
    if (list) list.push(entry)
    else byDay.set(key, [entry])
  }
  const days = Array.from({ length: 30 }, (_, index) => {
    const date = shiftDay(firstDay, index)
    const key = dayKey(date)
    const summary = summarize(byDay.get(key) ?? [])
    const costValue = summary.priced > 0 ? Number(summary.amount) : 0
    return {
      index,
      key,
      dateLabel: date.toLocaleDateString(locale.value, { month: 'short', day: 'numeric' }),
      summary,
      costValue,
    }
  })
  const useCost = days.some(d => d.costValue > 0)
  const maxValue = Math.max(1e-9, ...days.map(d => useCost ? d.costValue : d.summary.tokens))
  return days.map(day => {
    const raw = useCost ? day.costValue : day.summary.tokens
    const ratio = raw > 0 ? Math.max(0.1, raw / maxValue) : 0
    return { ...day, ratio }
  })
})

const entriesByDay = computed(() => {
  const map = new Map<string, UsageEntry[]>()
  for (const entry of serviceEntries.value) {
    const key = dayKey(new Date(usageDate(entry) * 1000))
    const list = map.get(key)
    if (list) list.push(entry)
    else map.set(key, [entry])
  }
  return map
})

const dailyGrid = computed(() => {
  const today = todayStart.value
  const rangeStart = shiftDay(today, -370)
  // Align rangeStart backward to Monday
  const dayOfWeek = (rangeStart.getDay() + 6) % 7
  const alignedStart = shiftDay(rangeStart, -dayOfWeek)
  const totalDays = Math.round((today.getTime() - alignedStart.getTime()) / 86400000) + 1
  const weekCount = Math.ceil(totalDays / 7)
  const dayCells: { key: string; label: string; tokens: number; costText: string; inRange: boolean }[] = []
  let maxTokens = 0
  for (let i = 0; i < weekCount * 7; i++) {
    const date = shiftDay(alignedStart, i)
    const inRange = date.getTime() <= today.getTime() && date.getTime() >= rangeStart.getTime()
    const key = dayKey(date)
    const summary = summarize(inRange ? (entriesByDay.value.get(key) ?? []) : [])
    if (inRange && summary.tokens > maxTokens) maxTokens = summary.tokens
    dayCells.push({
      key,
      label: date.toLocaleDateString(locale.value, { year: 'numeric', month: '2-digit', day: '2-digit' }),
      tokens: summary.tokens,
      costText: summaryMoney(summary),
      inRange,
    })
  }
  const weeks = Array.from({ length: weekCount }, (_, weekIdx) => {
    const slice = dayCells.slice(weekIdx * 7, weekIdx * 7 + 7)
    const cells = slice.map(cell => {
      const level = !cell.inRange || cell.tokens === 0 || maxTokens === 0
        ? 0
        : Math.min(4, Math.max(1, Math.ceil(Math.pow(cell.tokens / maxTokens, 0.55) * 4)))
      return { ...cell, level }
    })
    const weekStart = shiftDay(alignedStart, weekIdx * 7)
    const weekTokens = cells.reduce((sum, c) => sum + c.tokens, 0)
    const monthSwitch = Array.from({ length: 7 }, (_, offset) => shiftDay(alignedStart, weekIdx * 7 + offset))
      .find(d => d.getDate() === 1)
    const labelDate = weekIdx === 0 ? weekStart : monthSwitch
    return {
      key: weekStart.toISOString().slice(0, 10),
      weekLabel: `${weekStart.toLocaleDateString(locale.value, { month: 'short', day: 'numeric' })}`,
      tokens: weekTokens,
      monthLabel: labelDate ? labelDate.toLocaleDateString(locale.value, { month: 'short' }) : '',
      cells,
    }
  })

  // Deduplicate adjacent month labels that would overlap visually
  let lastLabeledIndex = -5
  for (let i = 0; i < weeks.length; i++) {
    if (weeks[i]!.monthLabel) {
      if (i - lastLabeledIndex < 4) weeks[i]!.monthLabel = ''
      else lastLabeledIndex = i
    }
  }
  return weeks
})

const weeklyBars = computed(() => {
  const maxTokens = Math.max(1, ...dailyGrid.value.map(w => w.tokens))
  return dailyGrid.value.map(week => ({
    ...week,
    ratio: week.tokens > 0 ? Math.max(0.12, week.tokens / maxTokens) : 0,
  }))
})

const cumulativeSeries = computed(() => {
  let running = 0
  const points = dailyGrid.value.map(week => {
    running += week.tokens
    return { ...week, cumulative: running }
  })
  const peak = Math.max(1, running)
  return points.map(point => ({
    ...point,
    ratio: point.cumulative > 0 ? Math.max(0.08, point.cumulative / peak) : 0,
  }))
})

const refreshing = computed(() => {
  if (refreshPending.value) return true
  const quotaBusy = service.value === 'codex' ? props.state.quota.refreshing : props.state.antigravity.refreshing
  const usageBusy = allDevices.value ? props.state.usageSync.status === 'syncing' : props.state.usage.refreshing
  return quotaBusy || usageBusy
})

const lastUpdatedText = computed(() => {
  if (refreshing.value) return t('刷新中…')
  const quotaTime = service.value === 'codex' ? props.state.quota.lastSuccess : props.state.antigravity.lastSuccess
  const usageTime = allDevices.value ? props.state.usageSync.lastSuccessAt : props.state.usage.scannedAt
  const latest = [quotaTime, usageTime].filter((v): v is number => v !== null).sort((a, b) => b - a)[0] ?? null
  if (latest === null) return t('尚未更新')
  const formatted = new Date(latest * 1000).toLocaleTimeString(locale.value, { hour: '2-digit', minute: '2-digit', hour12: false })
  return t('更新于 {time}', { time: formatted })
})

async function refreshNow() {
  refreshPending.value = true
  await Promise.all([
    execute(service.value === 'codex' ? 'refresh_codex' : 'refresh_antigravity'),
    allDevices.value ? syncUsageNow() : execute('scan_usage', { rescan: false }),
  ])
  refreshPending.value = false
}

async function openDashboard(page?: 'quota' | 'overview' | 'settings') {
  if (isDesktop) {
    await invoke('open_dashboard', { page: page ?? null })
  } else if (isPreview) {
    const params = new URLSearchParams(location.search)
    params.delete('popover')
    if (page) params.set('page', page)
    location.search = params.toString()
  }
}

async function hidePopover() {
  if (isDesktop) {
    await invoke('hide_popover')
  }
}

async function selectService(next: UsageService) {
  service.value = next
  if (isDesktop) {
    await invoke('set_popover_service', { service: next })
  }
}

async function togglePin() {
  pinned.value = !pinned.value
  if (isDesktop) {
    await invoke('set_popover_pinned', { pinned: pinned.value })
  }
}
</script>

<template>
  <div :class="isDesktop ? 'popover-host' : 'popover-preview-stage'" :data-preview-theme="previewTheme">
    <div v-if="!isDesktop && isPreview" class="popover-preview-toolbar">
      <button type="button" class="popover-pill-btn" @click="togglePreviewTheme">
        <Sun v-if="previewTheme === 'dark'" :size="13" />
        <Moon v-else :size="13" />
        {{ previewTheme === 'dark' ? t('浅色背景') : t('深色背景') }}
      </button>
    </div>

    <div class="popover-shell" :data-service="service">
      <header class="popover-header" data-tauri-drag-region>
        <div class="popover-header-left">
          <button type="button" class="popover-pill-btn" @click="openDashboard('quota')">
            <ChevronLeft :size="14" />
            <span>{{ t('打开主面板') }}</span>
          </button>
          <span class="popover-title" data-tauri-drag-region>{{ t('用量统计') }}</span>
        </div>
        <div class="popover-header-actions">
          <button
            type="button"
            class="popover-circle-btn"
            :class="{ active: pinned }"
            :aria-pressed="pinned"
            :aria-label="pinned ? t('取消固定') : t('固定窗口')"
            :title="pinned ? t('取消固定') : t('固定窗口')"
            @click="togglePin"
          >
            <PinOff v-if="pinned" :size="13" />
            <Pin v-else :size="13" />
          </button>
          <button
            type="button"
            class="popover-circle-btn"
            :aria-label="t('收起面板')"
            :title="t('收起面板')"
            @click="hidePopover"
          >
            <ChevronUp :size="14" />
          </button>
        </div>
      </header>

      <nav class="popover-service-row" :aria-label="t('服务筛选')">
        <button
          v-for="item in services"
          :key="item.id"
          type="button"
          class="popover-service-pill"
          :class="{ active: service === item.id }"
          :aria-pressed="service === item.id"
          @click="selectService(item.id)"
        >
          <span v-if="item.id === 'codex'" class="service-icon codex-icon" aria-hidden="true" />
          <img v-else class="service-icon" :src="antigravityIcon" alt="" aria-hidden="true" />
          <span>{{ item.name }}</span>
        </button>
      </nav>

      <div class="popover-bento-top">
        <section class="glass-card popover-quota-card" :class="activeQuota ? quotaTone(activeQuota.used) : 'unknown'">
          <div class="glass-card-head">
            <span class="glass-label">{{ activeQuota?.title ?? (service === 'codex' ? t('周额度') : t('最低剩余')) }}</span>
            <span v-if="activeQuota?.resetsAt != null" class="glass-sub tabular-nums">{{ resetText(activeQuota.resetsAt) }}</span>
          </div>

          <template v-if="activeQuota">
            <div class="popover-quota-reading">
              <div class="popover-quota-main">
                <strong class="popover-quota-value">
                  <AnimatedNumber :value="activeQuota.remaining" suffix="%" />
                </strong>
                <span class="glass-sub">{{ t('剩余') }}</span>
              </div>
              <span v-if="activeError" class="popover-stale-tag" role="status" :title="activeError">{{ activeError }}</span>
              <span v-else class="glass-sub tabular-nums">{{ t('已用 {percent}%', { percent: activeQuota.used }) }}</span>
            </div>

            <div class="popover-progress-track" aria-hidden="true">
              <div class="popover-progress-fill" :style="{ width: `${activeQuota.remaining}%` }" />
            </div>
          </template>

          <p v-else-if="activeError" class="popover-notice" role="status">{{ activeError }}</p>

          <template v-else>
            <div class="popover-quota-reading">
              <div class="popover-quota-main">
                <strong class="popover-quota-value"><span>—</span></strong>
              </div>
              <span class="glass-sub">{{ t('暂无额度数据') }}</span>
            </div>
            <div class="popover-progress-track" aria-hidden="true">
              <div class="popover-progress-fill" style="width: 0%" />
            </div>
          </template>

          <div class="popover-token-stats">
            <div>
              <span class="glass-micro">{{ t('最近一天 Tokens') }}</span>
              <strong class="tabular-nums">{{ sourceAvailable ? shortTokens(summary1d.tokens) : '—' }}</strong>
            </div>
            <div>
              <span class="glass-micro">{{ t('30 天 Tokens') }}</span>
              <strong class="tabular-nums">{{ sourceAvailable ? shortTokens(summary30d.tokens) : '—' }}</strong>
            </div>
            <div>
              <span class="glass-micro">{{ t('累计 Tokens') }}</span>
              <strong class="tabular-nums">{{ sourceAvailable ? shortTokens(summaryTotal.tokens) : '—' }}</strong>
            </div>
          </div>
        </section>

        <section v-if="service === 'codex'" class="glass-card popover-account-card">
          <div class="popover-account-top">
            <span class="glass-label">{{ t('账户') }}</span>
            <strong class="popover-plan-name">{{ planLabel }}</strong>
          </div>

          <div class="popover-account-rows">
            <div v-if="codexSecondary" class="popover-kv-row">
              <span class="glass-sub">{{ codexSecondary.title }}</span>
              <strong class="tabular-nums" :class="quotaTone(codexSecondary.used)">{{ codexSecondary.remaining }}%</strong>
            </div>
            <div class="popover-kv-row">
              <span class="glass-sub">{{ t('积分余额') }}</span>
              <strong class="tabular-nums">{{ creditsLabel }}</strong>
            </div>
          </div>

          <div class="popover-reset-badge">
            <div class="popover-logo-tile" aria-hidden="true">
              <span class="service-icon codex-icon" />
            </div>
            <div class="popover-reset-meta">
              <span class="glass-micro">{{ t('重置卡') }}</span>
              <strong class="tabular-nums">{{ resetCreditsLabel }}</strong>
            </div>
          </div>
        </section>

        <section v-else class="glass-card popover-account-card">
          <div class="popover-account-top">
            <span class="glass-label">{{ t('模型分组') }}</span>
            <span class="glass-sub">{{ t('数据来源') }} · {{ agSourceLabel }}</span>
          </div>
          <div v-if="agGroups.length" class="popover-ag-list">
            <div
              v-for="group in agGroups"
              :key="group.name"
              class="popover-kv-row popover-ag-row"
              :title="group.buckets.map(b => `${b.name}: ${b.disabled ? t('未启用') : b.remainingPercent === null ? t('未知') : `${Math.floor(b.remainingPercent)}%`}`).join('\n')"
            >
              <span class="popover-ag-name">{{ group.name }}</span>
              <span class="popover-ag-values">
                <span
                  v-for="bucket in group.buckets"
                  :key="bucket.id"
                  class="popover-ag-chip tabular-nums"
                  :class="bucket.disabled || bucket.remainingPercent === null ? 'unknown' : quotaTone(100 - bucket.remainingPercent)"
                >
                  <span v-if="bucket.shortWindow" class="popover-ag-win">{{ bucket.shortWindow }}</span>
                  {{ bucket.disabled ? t('未启用') : bucket.remainingPercent === null ? t('未知') : `${Math.floor(bucket.remainingPercent)}%` }}
                </span>
              </span>
            </div>
          </div>
          <div v-else class="popover-ag-empty glass-sub">{{ t('暂无额度数据') }}</div>
        </section>
      </div>

      <section class="glass-card popover-cost-card">
        <div class="popover-cost-side">
          <span class="glass-label">{{ t('成本估算') }}</span>
          <strong class="popover-cost-value tabular-nums" :class="{ 'unpriced-text': sourceAvailable && summary30d.count && !summary30d.priced }">
            {{ sourceAvailable ? summaryMoney(summary30d) : '—' }}
          </strong>
          <span class="glass-micro">{{ t('最近 30 天') }}</span>
        </div>

        <div class="popover-cost-chart" @mouseleave="hoveredCostDay = null">
          <div v-if="hoveredCostDay !== null" class="popover-floating-tip">
            {{ costBars[hoveredCostDay]!.dateLabel }} · {{ summaryMoney(costBars[hoveredCostDay]!.summary) }} · {{ shortTokens(costBars[hoveredCostDay]!.summary.tokens) }}
          </div>
          <div class="popover-bars-row" role="img" :aria-label="t('最近 30 天')">
            <button
              v-for="bar in costBars"
              :key="bar.key"
              type="button"
              class="popover-bar-slot"
              :class="{ hovered: hoveredCostDay === bar.index, active: bar.ratio > 0 }"
              :aria-label="`${bar.dateLabel}: ${summaryMoney(bar.summary)}`"
              @mouseenter="hoveredCostDay = bar.index"
              @focus="hoveredCostDay = bar.index"
            >
              <span class="popover-bar-fill" :style="{ height: `${Math.max(8, bar.ratio * 100)}%` }" />
            </button>
          </div>
          <div class="popover-bar-baseline" aria-hidden="true" />
        </div>

        <div class="popover-cost-side right">
          <span class="glass-label">{{ t('最近一天') }}</span>
          <strong class="popover-cost-value tabular-nums" :class="{ 'unpriced-text': sourceAvailable && summary1d.count && !summary1d.priced }">
            {{ sourceAvailable ? summaryMoney(summary1d) : '—' }}
          </strong>
          <span class="glass-micro">{{ t('估算值 · 非账单') }}</span>
        </div>
      </section>

      <section class="glass-card popover-activity-card">
        <div class="popover-activity-head">
          <span class="glass-label">{{ t('Token 活动') }}</span>
          <span class="popover-activity-tip tabular-nums">{{ hoveredActivity ? `${hoveredActivity.label} · ${hoveredActivity.detail}` : '' }}</span>
          <div class="popover-segmented" role="group" :aria-label="t('Token 活动')">
            <button
              v-for="mode in [{ id: 'daily', label: '每天' }, { id: 'weekly', label: '每周' }, { id: 'total', label: '累计' }] as const"
              :key="mode.id"
              type="button"
              class="popover-seg-btn"
              :class="{ active: activityMode === mode.id }"
              :aria-pressed="activityMode === mode.id"
              @click="activityMode = mode.id"
            >
              {{ t(mode.label) }}
            </button>
          </div>
        </div>

        <div ref="heatmapTrack" class="popover-activity-scroll" @mouseleave="hoveredActivity = null">
          <div v-if="activityMode === 'daily'" class="popover-heatmap-weeks">
            <div v-for="week in dailyGrid" :key="week.key" class="popover-heatmap-col">
              <div class="popover-heatmap-cells">
                <span
                  v-for="cell in week.cells"
                  :key="cell.key"
                  class="popover-heat-cell"
                  :data-level="cell.level"
                  :data-muted="!cell.inRange"
                  :title="cell.inRange ? `${cell.label} · ${cell.tokens.toLocaleString(locale)} Tokens · ${cell.costText}` : undefined"
                  @mouseenter="cell.inRange && (hoveredActivity = { label: cell.label, detail: `${shortTokens(cell.tokens)} Tokens` })"
                />
              </div>
              <span class="popover-month-label">{{ week.monthLabel }}</span>
            </div>
          </div>

          <div v-else-if="activityMode === 'weekly'" class="popover-activity-bars">
            <div
              v-for="week in weeklyBars"
              :key="week.key"
              class="popover-activity-bar-col"
              @mouseenter="hoveredActivity = { label: week.weekLabel, detail: `${shortTokens(week.tokens)} Tokens` }"
            >
              <div class="popover-activity-bar-wrap">
                <span class="popover-activity-bar" :class="{ active: week.tokens > 0 }" :style="{ height: `${Math.max(10, week.ratio * 100)}%` }" />
              </div>
              <span class="popover-month-label">{{ week.monthLabel }}</span>
            </div>
          </div>

          <div v-else class="popover-activity-bars">
            <div
              v-for="point in cumulativeSeries"
              :key="point.key"
              class="popover-activity-bar-col"
              @mouseenter="hoveredActivity = { label: point.weekLabel, detail: `${shortTokens(point.cumulative)} Tokens` }"
            >
              <div class="popover-activity-bar-wrap">
                <span class="popover-activity-bar cumulative" :class="{ active: point.cumulative > 0 }" :style="{ height: `${Math.max(8, point.ratio * 100)}%` }" />
              </div>
              <span class="popover-month-label">{{ point.monthLabel }}</span>
            </div>
          </div>
        </div>
      </section>

      <footer class="popover-footer">
        <span class="glass-sub tabular-nums">{{ lastUpdatedText }}</span>
        <div class="popover-footer-actions">
          <button
            type="button"
            class="popover-circle-btn"
            :disabled="refreshing"
            :aria-label="t('刷新')"
            :title="t('刷新')"
            @click="refreshNow"
          >
            <RefreshCw :size="13" :class="{ spinning: refreshing }" />
          </button>
          <button
            type="button"
            class="popover-circle-btn"
            :aria-label="t('打开设置')"
            :title="t('打开设置')"
            @click="openDashboard('settings')"
          >
            <Settings :size="13" />
          </button>
        </div>
      </footer>
    </div>

    <div v-if="!isDesktop && isPreview" class="popover-preview-trigger">
      <span class="popover-trigger-dot" :class="activeQuota ? quotaTone(activeQuota.used) : 'unknown'" />
      <span class="tabular-nums">{{ activeQuota ? `${activeQuota.title} ${activeQuota.remaining}% · ${resetText(activeQuota.resetsAt)}` : 'Codex Quota' }}</span>
    </div>
  </div>
</template>

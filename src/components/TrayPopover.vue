<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { TooltipContent, TooltipPortal, TooltipProvider, TooltipRoot, TooltipTrigger } from 'reka-ui'
import { ChevronLeft, ChevronUp, Moon, Pin, PinOff, RefreshCw, Settings, Sun } from '@lucide/vue'
import { actionError, connected, execute, isDesktop, isPreview, usageRevision, windowVisible } from '@/lib/app'
import { previewTraySummary } from '@/lib/preview'
import { locale, quotaErrorText, t } from '@/lib/i18n'
import { availableResetCredits, compactCountdown, dateText, dayKey, nextCreditExpiry, quotaLabel, shiftDay, shortTokens, startOfDay, summarize, summaryMoney } from '@/lib/usage'
import type { AppSnapshot, TraySummary, UsageService } from '@/types'
import AnimatedNumber from './AnimatedNumber.vue'
import antigravityIcon from '@/assets/antigravity.svg?url'

const props = defineProps<{ state: AppSnapshot; now: number }>()

const service = ref<UsageService>('codex')
const pinned = ref(false)
const previewHidden = ref(false)
const activityMode = ref<'daily' | 'weekly' | 'total'>('daily')
const refreshPending = ref(false)
const hoveredCostDay = ref<number | null>(null)
const hoveredActivity = ref('')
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

const serviceReady = ref(!isDesktop)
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
  if (event.key === 'Escape' && !pinned.value) {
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
    serviceReady.value = true
  }
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeydown)
  unlistenPopover?.()
})

watch([service, activityMode], () => {
  hoveredCostDay.value = null
  hoveredActivity.value = ''
})

function moveChartFocus(event: KeyboardEvent, step = 1) {
  const delta = { ArrowLeft: -step, ArrowRight: step, ArrowUp: -1, ArrowDown: 1 }[event.key]
  if (!delta) return
  event.preventDefault()
  const points = Array.from((event.currentTarget as HTMLElement).querySelectorAll<HTMLElement>('[tabindex]'))
  points[points.indexOf(event.target as HTMLElement) + delta]?.focus()
}

const services = [
  { id: 'codex', name: 'Codex' },
  { id: 'antigravity', name: 'Antigravity' },
] as const

const midnight = computed(() => startOfDay(new Date(props.now * 1000)).getTime())
const todayStart = computed(() => new Date(midnight.value))
const starts = computed(() => Array.from({ length: 371 }, (_, i) => shiftDay(todayStart.value, i - 370).getTime() / 1000))
const summary = shallowRef<TraySummary>()
const scanned = computed(() => props.state.usage.scannedAt !== null)
const sourceAvailable = computed(() => scanned.value && !!summary.value)
const loadingSummary = computed(() => props.state.usage.refreshing || scanned.value && !summary.value && !actionError.value)
const empty = summarize([])
const summary1d = computed(() => summary.value?.last24h ?? empty)
const summary30d = computed(() => summary.value?.last30d ?? empty)
const summaryTotal = computed(() => summary.value?.total ?? empty)
const active = computed(() => windowVisible.value && !previewHidden.value && serviceReady.value && connected.value)
const minute = computed(() => Math.floor(props.now / 60))
const previewRecords = computed(() => isPreview ? props.state.usage.records : undefined)
watch([active, scanned, service, usageRevision, starts, minute, previewRecords], async ([visible, available, selected, , days, , records], previous, onCleanup) => {
  if (selected !== previous[2] || days !== previous[4] || !available) summary.value = undefined
  if (!visible || !available) return
  const now = props.now
  if (records) {
    summary.value = previewTraySummary(records, selected, days, now)
    return
  }
  let current = true
  onCleanup(() => { current = false })
  await invoke<TraySummary>('get_usage_tray', { service: selected, starts: days, now }).then(
    result => { if (current) summary.value = result },
    error => { if (current) actionError.value = String(error) },
  )
}, { immediate: true })
if (isDesktop) {
  watch(active, async () => {
    await nextTick()
    await invoke('popover_ready')
  }, { once: true })
}

const codexQuotas = computed(() => {
  const { windows, individualLimit } = props.state.quota
  if (!windows.length && individualLimit) {
    return [{ label: '', title: t('个人支出限额'), remaining: individualLimit.remainingPercent, resetsAt: individualLimit.resetsAt }]
  }
  const main = windows.filter(window => window.bucket === 'codex')
  const preferred = main.length ? main : windows
  const hourly = preferred.find(window => window.durationMinutes === 300)
  const weekly = preferred.find(window => window.durationMinutes === 10080)
  const selected = [hourly, weekly, ...preferred].filter(window => window !== undefined)
  return [...new Set(selected)].slice(0, 2).map(window => {
    const title = quotaLabel(window.durationMinutes, window.label)
    return {
      label: window.durationMinutes === 300 ? '5h' : window.durationMinutes === 10080 ? '7d' : title,
      title: window.bucket === 'codex' ? title : window.name + ' · ' + title,
      remaining: 100 - window.usedPercent, resetsAt: window.resetsAt,
    }
  })
})

const planLabel = computed(() => {
  const raw = props.state.quota.planType?.trim()
  if (!raw) return ''
  const key = raw.toLowerCase()
  return planLabels[key] ?? raw.replace(/_/g, ' ').replace(/\b\w/g, c => c.toUpperCase())
})

const accountLimit = computed(() => props.state.quota.windows.length ? props.state.quota.individualLimit : null)
const hasAccount = computed(() => props.state.quota.credits || props.state.quota.resetCredits || accountLimit.value)
const creditsLabel = computed(() => {
  const credits = props.state.quota.credits
  return credits?.kind === 'unlimited' ? t('不限量') : credits?.balance
})

const availableCredits = computed(() => availableResetCredits(props.state.quota.resetCredits))
const expiry = computed(() => nextCreditExpiry(availableCredits.value, props.now))
const expiryText = computed(() => {
  if (!expiry.value) return ''
  if (expiry.value.summary) return expiry.value.summary
  const date = new Date(expiry.value.expiresAt * 1000).toLocaleString(locale.value, {
    month: 'short', day: 'numeric', hour: '2-digit', minute: '2-digit', hourCycle: 'h23',
  })
  const complete = availableCredits.value.length === props.state.quota.resetCredits?.availableCount && availableCredits.value.every(credit => credit.expiresAt !== null)
  return t(complete && availableCredits.value.length > 1 ? '最早 {date} 到期' : '{date} 到期', { date })
})

const agGroups = computed(() => props.state.antigravity.groups.map(group => ({
  name: props.state.settings.antigravitySource === 'ide' && group.name === 'IDE 本地快照' ? t('IDE 本地快照') : group.name,
  buckets: group.buckets.map(bucket => ({
    ...bucket,
    shortWindow: bucket.window === '5h' ? '5h' : bucket.window === 'weekly' ? '7d' : '',
  })),
})))

const agBuckets = computed(() => agGroups.value.flatMap(group =>
  group.buckets.map(bucket => ({
    ...bucket,
    groupName: group.name,
  })),
))

const agQuotas = computed(() => {
  const minima = new Map<string, { label: string; title: string; remaining: number; resetsAt: number | null }>()
  for (const bucket of agBuckets.value) {
    if (bucket.disabled || bucket.remainingPercent === null) continue
    const label = bucket.shortWindow
    const current = minima.get(label)
    if (!current || bucket.remainingPercent < current.remaining) {
      minima.set(label, { label, title: bucket.groupName + ' · ' + bucket.name, remaining: bucket.remainingPercent, resetsAt: bucket.resetsAt })
    }
  }
  return ['5h', '7d', ''].flatMap(label => minima.get(label) ?? [])
})

const agSourceLabel = computed(() => ({
  ide: 'IDE',
  desktop: t('Antigravity 桌面 App'),
  cli: 'CLI',
}[props.state.settings.antigravitySource]))

const quotaRows = computed(() => service.value === 'codex' ? codexQuotas.value : agQuotas.value)
const activeQuota = computed(() => quotaRows.value[0])
const quotaHeading = computed(() => {
  if (service.value === 'antigravity') return t('最低剩余')
  return activeQuota.value?.label === '' ? t('个人支出限额') : t('剩余额度')
})

function quotaColor(remaining: number) {
  return remaining <= 0 ? 'exhausted' : remaining <= 20 ? 'warning' : 'normal'
}

function resetText(resetsAt: number | null) {
  if (resetsAt === null) return '—'
  if (resetsAt - props.now > 7 * 86400) return dateText(resetsAt)
  return compactCountdown(resetsAt, props.now)
}

const quotaBusy = computed(() => service.value === 'codex' ? props.state.quota.refreshing : props.state.antigravity.refreshing)
const activeError = computed(() => {
  if (service.value === 'codex') {
    if (!props.state.settings.monitoringEnabled) return t('Codex 监测已关闭，可在设置中开启。')
    return props.state.quota.error ? quotaErrorText(props.state.quota.error, props.state.quota.retrySeconds) : null
  }
  if (!props.state.settings.antigravityEnabled) return t('Antigravity 监测已关闭，可在设置中开启。')
  return props.state.antigravity.error ? quotaErrorText(props.state.antigravity.error, props.state.antigravity.retrySeconds) : null
})

const costBars = computed(() => {
  const summary30Days = summary.value?.days.slice(-30) ?? []
  const firstDay = shiftDay(todayStart.value, -29)
  const days = Array.from({ length: 30 }, (_, index) => {
    const date = shiftDay(firstDay, index)
    const key = dayKey(date)
    const summary = summary30Days[index] ?? empty
    const costValue = summary.priced > 0 ? Number(summary.amount) : 0
    return {
      index,
      key,
      dateLabel: date.toLocaleDateString(locale.value, { month: 'short', day: 'numeric' }),
      summary,
      costValue,
    }
  })
  const peak = Math.max(0, ...days.map(day => day.costValue))
  return days.map(day => ({ ...day, ratio: day.costValue > 0 ? day.costValue / peak : 0 }))
})
const activeCost = computed(() => hoveredCostDay.value === null ? null : costBars.value[hoveredCostDay.value])
const displayedCost = computed(() => activeCost.value?.summary ?? summary30d.value)

const todayKey = computed(() => dayKey(todayStart.value))
const dailyGrid = computed(() => {
  const days = summary.value?.days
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
    const summary = days?.[i - dayOfWeek] ?? empty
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
      return { ...cell, level, tip: `${cell.label} · ${shortTokens(cell.tokens)} Tokens` }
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
      if (i - lastLabeledIndex < 4 || i > weeks.length - 4) weeks[i]!.monthLabel = ''
      else lastLabeledIndex = i
    }
  }
  return weeks
})

const activityBars = computed(() => {
  let running = 0
  const totals = dailyGrid.value.map(week => {
    running += week.tokens
    return activityMode.value === 'total' ? running : week.tokens
  })
  const peak = Math.max(1, ...totals)
  return dailyGrid.value.map((week, i) => ({
    key: week.key, monthLabel: week.monthLabel, ratio: totals[i]! / peak,
    tip: `${week.weekLabel} · ${shortTokens(totals[i]!)} Tokens`,
  }))
})

const refreshing = computed(() => refreshPending.value || quotaBusy.value || props.state.usage.refreshing)

const lastUpdatedText = computed(() => {
  const quotaTime = service.value === 'codex' ? props.state.quota.lastSuccess : props.state.antigravity.lastSuccess
  if (quotaTime === null) return t('尚未更新')
  const formatted = new Date(quotaTime * 1000).toLocaleTimeString(locale.value, { hour: '2-digit', minute: '2-digit', hourCycle: 'h23' })
  return t('更新于 {time}', { time: formatted })
})

async function refreshNow() {
  refreshPending.value = true
  await Promise.all([
    execute(service.value === 'codex' ? 'refresh_codex' : 'refresh_antigravity'),
    execute('scan_usage', { rescan: false }),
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
  } else {
    previewHidden.value = true
    pinned.value = false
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

    <div v-if="!previewHidden" class="popover-shell" :data-service="service">
      <header class="popover-header" data-tauri-drag-region>
        <button type="button" class="popover-pill-btn" @click="openDashboard()">
          <ChevronLeft :size="14" />{{ t('打开主面板') }}
        </button>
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

      <div class="popover-bento-top">
        <section class="glass-card popover-quota-card">
          <div class="glass-card-head">
            <span class="glass-label">{{ quotaHeading }}<template v-if="service === 'codex' && !hasAccount && planLabel"> · {{ planLabel }}</template></span>
            <span v-if="activeError && quotaRows.length" class="popover-stale-tag" role="status" :title="activeError">{{ t('上次读数已过期。') }}</span>
            <span v-else-if="quotaRows.length" class="glass-sub">{{ t('距重置') }}</span>
          </div>
          <div v-if="quotaRows.length" class="popover-quota-rows">
            <div v-for="row in quotaRows" :key="row.title" class="popover-quota-row" :class="quotaColor(row.remaining)" :title="row.title">
              <span v-if="row.label || service === 'antigravity'" class="popover-window">{{ row.label || t('额度') }}</span>
              <div class="popover-meter" aria-hidden="true">
                <span v-for="index in 5" :key="index"><i :style="{ width: Math.min(100, Math.max(0, row.remaining * 5 - (index - 1) * 100)) + '%' }" /></span>
              </div>
              <strong><AnimatedNumber :value="Math.floor(row.remaining)" suffix="%" /></strong>
              <span class="popover-reset-time" :title="row.resetsAt === null ? t('重置时间未知') : new Date(row.resetsAt * 1000).toLocaleString(locale)">{{ resetText(row.resetsAt) }}</span>
            </div>
          </div>
          <p v-else-if="activeError" class="popover-notice" role="status" :title="activeError">{{ activeError }}</p>
          <span v-else class="glass-sub">{{ quotaBusy ? t('读取中…') : t('暂无额度数据') }}</span>

          <div class="popover-token-stats">
            <div v-for="item in [{ label: t('最近一天 Tokens'), summary: summary1d }, { label: t('30 天 Tokens'), summary: summary30d }, { label: t('累计 Tokens'), summary: summaryTotal }]" :key="item.label">
              <span class="glass-micro">{{ item.label }}</span>
              <strong :title="sourceAvailable ? item.summary.tokens.toLocaleString(locale) : undefined">{{ sourceAvailable ? shortTokens(item.summary.tokens) : '—' }}</strong>
            </div>
          </div>
        </section>

        <section v-if="service === 'codex' && hasAccount" class="glass-card popover-account-card">
          <div class="popover-account-top">
            <span class="glass-label">{{ t('账户') }}</span>
            <strong v-if="planLabel" class="popover-plan-name" :title="planLabel">{{ planLabel }}</strong>
          </div>
          <div v-if="state.quota.credits" class="popover-kv-row">
            <span class="glass-sub">{{ t('积分余额') }}</span>
            <strong :title="creditsLabel">{{ creditsLabel }}</strong>
          </div>
          <div v-if="accountLimit" class="popover-kv-row" :title="accountLimit.resetsAt === null ? t('重置时间未知') : dateText(accountLimit.resetsAt, true)">
            <span class="glass-sub">{{ t('个人支出限额') }}</span>
            <strong>{{ t('剩余 {percent}%', { percent: Math.floor(accountLimit.remainingPercent) }) }}</strong>
          </div>
          <div v-if="state.quota.resetCredits" class="popover-reset-meta">
            <div class="popover-kv-row">
              <span class="glass-sub">{{ t('重置卡') }}</span>
              <strong>{{ t('{count} 张可用', { count: state.quota.resetCredits.availableCount }) }}</strong>
            </div>
            <TooltipProvider v-if="expiry" :delay-duration="200"><TooltipRoot>
              <TooltipTrigger as="span" tabindex="0" class="popover-credit-expiry glass-sub tabular-nums" :data-tone="expiry.tone">{{ expiryText }}</TooltipTrigger>
              <TooltipPortal><TooltipContent class="source-info-tooltip" side="top" :side-offset="3">{{ dateText(expiry.expiresAt, true) }}</TooltipContent></TooltipPortal>
            </TooltipRoot></TooltipProvider>
          </div>
        </section>

        <section v-else-if="service === 'antigravity' && agGroups.length" class="glass-card popover-account-card">
          <div class="popover-account-top">
            <span class="glass-label">{{ t('模型分组') }}</span>
            <span class="glass-sub" :title="t('数据来源')">{{ agSourceLabel }}</span>
          </div>
          <div class="popover-ag-list">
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
                  :class="bucket.disabled || bucket.remainingPercent === null ? 'unknown' : quotaColor(bucket.remainingPercent)"
                >
                  <span v-if="bucket.shortWindow" class="popover-ag-win">{{ bucket.shortWindow }}</span>
                  {{ bucket.disabled ? t('未启用') : bucket.remainingPercent === null ? t('未知') : `${Math.floor(bucket.remainingPercent)}%` }}
                </span>
              </span>
            </div>
          </div>
        </section>
      </div>

      <section class="glass-card popover-cost-card">
        <div class="popover-cost-head">
          <span class="glass-label">{{ t('估算费用') }}</span>
          <span class="glass-sub">{{ activeCost?.dateLabel ?? t('最近 30 天') }}</span>
          <strong class="popover-cost-value" :title="sourceAvailable ? summaryMoney(displayedCost) : undefined" :class="{ 'unpriced-text': sourceAvailable && displayedCost.count && !displayedCost.priced }">
            {{ sourceAvailable ? summaryMoney(displayedCost) : '—' }}
          </strong>
        </div>
        <div class="popover-cost-side">
          <span class="glass-sub">{{ t('最近一天') }}</span>
          <strong class="popover-cost-value" :title="sourceAvailable ? summaryMoney(summary1d) : undefined" :class="{ 'unpriced-text': sourceAvailable && summary1d.count && !summary1d.priced }">
            {{ sourceAvailable ? summaryMoney(summary1d) : '—' }}
          </strong>
          <span class="glass-micro">{{ t('估算值 · 非账单') }}</span>
        </div>
        <div v-if="sourceAvailable" class="popover-bars-row" role="group" :aria-label="t('最近 30 天')"
          @mouseleave="hoveredCostDay = null" @focusout="hoveredCostDay = null" @keydown="moveChartFocus($event)">
          <span
            v-for="bar in costBars" :key="bar.key" class="popover-bar-slot" role="img"
            :tabindex="bar.index === costBars.length - 1 ? 0 : -1"
            :aria-label="`${bar.dateLabel} · ${summaryMoney(bar.summary)} · ${shortTokens(bar.summary.tokens)} Tokens`"
            :title="`${bar.dateLabel} · ${summaryMoney(bar.summary)} · ${shortTokens(bar.summary.tokens)} Tokens`"
            @mouseenter="hoveredCostDay = bar.index" @focus="hoveredCostDay = bar.index"
          >
            <span v-if="bar.ratio" class="popover-bar-fill" :style="{ height: `${bar.ratio * 100}%` }" />
          </span>
        </div>
        <span v-else class="glass-sub">{{ loadingSummary ? t('读取中…') : scanned ? '—' : t('无记录') }}</span>
      </section>

      <section class="glass-card popover-activity-card">
        <div class="popover-activity-head">
          <span class="glass-label">{{ t('Token 活动') }}</span>
          <span class="popover-activity-tip tabular-nums">{{ hoveredActivity }}</span>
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

        <div v-if="sourceAvailable" class="popover-activity-grid" @mouseleave="hoveredActivity = ''" @focusout="hoveredActivity = ''"
          @keydown="moveChartFocus($event, activityMode === 'daily' ? 7 : 1)">
          <template v-if="activityMode === 'daily'">
            <div v-for="week in dailyGrid" :key="week.key" class="popover-activity-col">
              <div class="popover-heatmap-cells">
                <span v-for="cell in week.cells" :key="cell.key" class="popover-heat-cell" :data-level="cell.level"
                  :role="cell.inRange ? 'img' : undefined" :aria-label="cell.inRange ? cell.tip : undefined"
                  :tabindex="cell.inRange ? cell.key === todayKey ? 0 : -1 : undefined"
                  :title="cell.inRange ? `${cell.label} · ${cell.tokens.toLocaleString(locale)} Tokens · ${cell.costText}` : undefined"
                  @mouseenter="hoveredActivity = cell.inRange ? cell.tip : ''" @focus="hoveredActivity = cell.tip" />
              </div>
              <span class="popover-month-label">{{ week.monthLabel }}</span>
            </div>
          </template>
          <template v-else>
            <div v-for="(week, i) in activityBars" :key="week.key" class="popover-activity-col">
              <span class="popover-activity-bar-wrap" role="img" :tabindex="i === activityBars.length - 1 ? 0 : -1"
                :aria-label="week.tip" @mouseenter="hoveredActivity = week.tip" @focus="hoveredActivity = week.tip">
                <span v-if="week.ratio" class="popover-activity-bar" :style="{ height: `${week.ratio * 100}%` }" />
              </span>
              <span class="popover-month-label">{{ week.monthLabel }}</span>
            </div>
          </template>
        </div>
        <span v-else class="glass-sub">{{ loadingSummary ? t('读取中…') : scanned ? '—' : t('无记录') }}</span>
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

    <button v-if="isPreview" type="button" class="popover-preview-trigger" @click="previewHidden = !previewHidden">
      <span class="popover-trigger-dot" :class="activeQuota ? quotaColor(activeQuota.remaining) : 'unknown'" />
      <span class="tabular-nums">{{ activeQuota ? `${activeQuota.title} ${Math.floor(activeQuota.remaining)}% · ${resetText(activeQuota.resetsAt)}` : 'Codex Quota' }}</span>
    </button>
  </div>
</template>

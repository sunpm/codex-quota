<script setup lang="ts">
import { computed, defineAsyncComponent, nextTick, onBeforeUnmount, onMounted, provide, ref, shallowRef, watch } from 'vue'
import { useCanAnimate } from '@number-flow/vue'
import { ChartNoAxesCombined, List, ChartPie, ChevronRight, Settings as SettingsIcon, RefreshCw, Download, X } from '@lucide/vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { backendText, locale, t } from './lib/i18n'
import { localizePreview } from './lib/preview'
import type { Page, SettingsSection, UsageService, UsageSummary } from './types'
import { actionError, connected, execute, initialize, isDesktop, isPreview, openUpdates, snapshot, usageRevision, windowVisible } from './lib/app'
import { availableResetCredits, countdownTickMs, dateText, percent, serviceName, shortTokens, shiftDay, startOfDay, summarize, summaryMoney } from './lib/usage'
import { chartReturn, monitoredServices, preferredService, restoreChartOverview, serviceFor, usageServices, useUsageFilters } from './lib/usage-filters'
import { Button } from './components/ui/button'
import SettingsPanel from './components/SettingsPanel.vue'
import TrayPopover from './components/TrayPopover.vue'
import UpdateResultDialog from './components/UpdateResultDialog.vue'
import InstalledReleaseNotesDialog from './components/InstalledReleaseNotesDialog.vue'
import NotificationGuide from './components/NotificationGuide.vue'
import SlidingSelection from './components/SlidingSelection.vue'
import ServiceFilter from './components/ServiceFilter.vue'
import appIcon from '../src-tauri/icons/128x128.png'

const UsagePanel = defineAsyncComponent(() => import('./components/UsagePanel.vue'))
const QuotaPanel = defineAsyncComponent(() => import('./components/QuotaPanel.vue'))
const searchParams = new URLSearchParams(location.search)
const isPopover = searchParams.has('popover')
if (isPopover) document.documentElement.classList.add('popover-mode')
const requestedPage = searchParams.get('page')
const initialPage: Page = requestedPage === 'overview' || requestedPage === 'details' || requestedPage === 'quota' || requestedPage === 'settings' ? requestedPage : isDesktop ? 'quota' : 'overview'

const updateLabel = computed(() => {
  const { status, version, progress } = snapshot.value.update
  switch (status) {
    case 'available': return t('更新至 v{version}', { version: version ?? '' })
    case 'downloading': return t('正在下载{progress}', { progress: progress == null ? '' : ` ${Math.round(progress)}%` })
    case 'installing': return t('正在安装…')
    case 'installError': return t('重试更新')
    default: return ''
  }
})
const page = ref<Page>(initialPage)
const quotaPeriod = ref(24)
const settingsSections = { general: '通用', monitoring: '监测与通知', usage: '用量与定价' } as const
const settingsSection = ref<SettingsSection>('general')
const settingsExpanded = ref(initialPage === 'settings')
let quotaChartScroll = 0
let rankingScroll = 0
let hiddenScroll = 0
const numberMotionSupported = useCanAnimate()
provide('numberAnimations', computed(() => snapshot.value.settings.animations && numberMotionSupported.value))
const pageContent = ref<HTMLElement | null>(null)
const now = ref(Date.now() / 1000)
const startedAt = now.value
const navigation = [{ id: 'overview', label: '用量', icon: ChartNoAxesCombined }, { id: 'details', label: '明细', icon: List }, { id: 'quota', label: '额度', icon: ChartPie }] as const
const isUsage = computed(() => ['overview', 'details'].includes(page.value))
const pageServices = computed(() => page.value === 'quota' ? monitoredServices.value : usageServices.value)
const pageService = computed(() => serviceFor(pageServices.value))
const viewState = computed(() => isPreview && locale.value === 'en' ? localizePreview(snapshot.value, t) : snapshot.value)
const { period: usagePeriod, customRange } = useUsageFilters(() => page.value)
function showRange(from: number, to: number) {
  customRange.value = { from, to }
  usagePeriod.value = 'custom'
  pageContent.value?.scrollTo(0, 0)
  document.querySelector<HTMLButtonElement>('.usage-period-trigger')?.focus()
}
function refreshUsage() {
  return execute('scan_usage', { rescan: false })
}
const usageRefreshLabel = computed(() => {
  const { refreshing, scannedAt } = snapshot.value.usage
  if (refreshing) return t('刷新中…')
  if (scannedAt === null) return t('刷新')
  const minutes = Math.max(0, Math.floor((now.value - scannedAt) / 60))
  if (minutes < 1) return t('刚刚刷新')
  const unit = minutes < 60 ? 'minute' : minutes < 1440 ? 'hour' : 'day'
  const elapsed = Math.floor(minutes / { minute: 1, hour: 60, day: 1440 }[unit])
  const time = new Intl.RelativeTimeFormat(locale.value).format(-elapsed, unit)
  return t('{time}刷新', { time })
})
const title = computed(() => t(page.value === 'settings' ? settingsSections[settingsSection.value] : navigation.find(item => item.id === page.value)!.label))
const liveUsageRange = computed(() => isUsage.value && (usagePeriod.value.startsWith('cycle') || usagePeriod.value === '24h' || usagePeriod.value === 'today'))
const calendarKey = computed(() => {
  const date = new Date(now.value * 1000)
  return `${startOfDay(date).getTime() / 1000}|${date.getTimezoneOffset()}|${Intl.DateTimeFormat().resolvedOptions().timeZone}`
})
// 切页和未发现变化的扫描不会改变统计范围。滚动窗口按分钟推进，新记录立即纳入。
const usageDataTime = ref(startedAt)
watch(usageRevision, () => { usageDataTime.value = snapshot.value.usage.scannedAt ?? startedAt })
const usageClock = computed(() => {
  const live = liveUsageRange.value || chartReturn.value?.page === 'quota' || chartReturn.value?.dateRange.period === 'today'
  const boundary = live ? Math.floor(now.value / 60) * 60 : Number(calendarKey.value.split('|')[0])
  return { current: now.value, now: Math.max(usageDataTime.value, boundary), calendar: calendarKey.value }
})
const todayResult = shallowRef<UsageSummary>()
const todayAvailable = computed(() => snapshot.value.usage.scannedAt !== null && (!isDesktop || !!todayResult.value))
const showToday = computed(() => !isPopover && windowVisible.value && snapshot.value.settings.todayMetrics.length > 0 && snapshot.value.usage.scannedAt !== null)
if (isDesktop && !isPopover) {
  watch([showToday, usageRevision, pageService, calendarKey], async ([show, , service, calendar], previous, onCleanup) => {
    if (service !== previous[2] || calendar !== previous[3]) todayResult.value = undefined
    if (!show) return
    let current = true
    onCleanup(() => { current = false })
    const from = Number(calendar.split('|')[0])
    await invoke<UsageSummary>('get_usage_today', { service, from, now: Date.now() / 1000 }).then(
      result => { if (current) todayResult.value = result },
      error => { if (current) actionError.value = String(error) },
    )
  }, { immediate: true })
}
const today = computed(() => {
  if (!isPreview) return todayResult.value ?? summarize([])
  const until = usageClock.value.now
  const from = startOfDay(new Date(until * 1000)).getTime() / 1000
  return summarize(snapshot.value.usage.records.filter(record =>
    (pageService.value === 'all' || record.service === pageService.value) && record.date >= from && record.date <= until))
})
const todayItems = computed(() => [
  { key: 'tokens', label: t('Token'), value: shortTokens(today.value.tokens), title: today.value.tokens.toLocaleString(locale.value) },
  { key: 'cost', label: locale.value === 'en' ? 'Est. cost' : t('估算费用'), value: summaryMoney(today.value), title: t('API 等价估算，非订阅账单') },
  { key: 'records', label: t('用量记录数'), value: t('{count} 条', { count: shortTokens(today.value.count) }), title: t('已解析的用量事件数，不代表全部网络请求数') },
  { key: 'hitRate', label: t('缓存命中率'), value: percent(today.value.hitRate), title: t('缓存命中 ÷ 全部输入') },
].filter(item => snapshot.value.settings.todayMetrics.includes(item.key)))
const sidebarWidth = ref(168)
const darkQuery = matchMedia('(prefers-color-scheme: dark)')
let unlisten: (() => void) | undefined
const menuListeners: (() => void)[] = []
let clock: ReturnType<typeof setTimeout> | undefined
function nextTickDelay(current: number) {
  const tomorrow = shiftDay(startOfDay(new Date(current * 1000)), 1).getTime() - current * 1000
  let delay = Math.max(1000, tomorrow)
  for (const retry of [snapshot.value.quota.retry, snapshot.value.antigravity.retry]) {
    if (retry && retry.at > current) delay = Math.min(delay, Math.ceil((retry.at - current) * 1000))
  }
  if (isPopover || liveUsageRange.value) delay = Math.min(delay, 60_000 - current * 1000 % 60_000)
  if (isPopover || page.value === 'quota') {
    const deadlines = [
      ...snapshot.value.quota.windows.map(window => window.resetsAt),
      snapshot.value.quota.individualLimit?.resetsAt,
      ...availableResetCredits(snapshot.value.quota.resetCredits).map(credit => credit.expiresAt),
      ...snapshot.value.antigravity.groups.flatMap(group => group.buckets.map(bucket => bucket.resetsAt)),
    ]
    const tick = countdownTickMs(deadlines, current)
    if (tick !== null) delay = Math.min(delay, tick)
    if (!isPopover && Object.keys(snapshot.value.quota.history).length) delay = Math.min(delay, 60_000)
  } else if (isUsage.value && snapshot.value.usage.scannedAt !== null) {
    const elapsed = Math.max(0, current - snapshot.value.usage.scannedAt)
    if (elapsed < 3600) delay = Math.min(delay, 60_000)
    else if (elapsed < 86400) delay = Math.min(delay, 3_600_000)
  }
  return delay
}
function scheduleClock() {
  clearTimeout(clock)
  if (!windowVisible.value) return
  const current = Date.now() / 1000
  now.value = current
  clock = setTimeout(scheduleClock, nextTickDelay(current))
}
watch(() => snapshot.value.settings.animations, enabled => document.documentElement.classList.toggle('no-animation', !enabled), { immediate: true })
watch([page, settingsSection], ([value]) => { pageContent.value?.scrollTo(0, value === 'quota' ? quotaChartScroll : 0); scheduleClock() }, { flush: 'post' })
watch(snapshot, scheduleClock)
watch(windowVisible, scheduleClock)
watch(usagePeriod, scheduleClock)
function updateTheme() { document.documentElement.classList.toggle('dark', darkQuery.matches) }
function restoreScroll() {
  if (hiddenScroll) pageContent.value?.scrollTo(0, hiddenScroll)
  hiddenScroll = 0
}
function navigate(value: Page, returnToChart = false) {
  settingsExpanded.value = value === 'settings'
  if (page.value === value) return
  hiddenScroll = 0
  const returningToQuota = value === 'quota' && chartReturn.value?.page === 'quota'
  if (page.value === 'quota' && value === 'details') quotaChartScroll = pageContent.value?.scrollTop ?? 0
  if (chartReturn.value?.performance) {
    if (value === 'details' && page.value === 'overview') rankingScroll = pageContent.value?.scrollTop ?? 0
    if (returnToChart) hiddenScroll = rankingScroll
  }
  if (returnToChart) restoreChartOverview()
  else if (value === 'overview' || returningToQuota) chartReturn.value = null
  if (value === 'quota' && !returningToQuota) {
    quotaChartScroll = 0
    void execute('refresh_quota')
  }
  page.value = value
  if (returnToChart && isPreview) void nextTick(restoreScroll)
}
function keydown(event: KeyboardEvent) {
  if (!(event.metaKey || event.ctrlKey)) return
  if (event.key === ',') { event.preventDefault(); navigate('settings') }
  else if (event.key.toLowerCase() === 'r') { event.preventDefault(); if (isUsage.value) void refreshUsage() }
}
function closeActiveView() {
  const dialog = Array.from(document.querySelectorAll('[data-slot="dialog-content"][data-state="open"]')).at(-1)
  if (dialog) {
    dialog.querySelector<HTMLButtonElement>('[data-slot="dialog-close"]')?.click()
    return
  }
  void getCurrentWindow().close().catch(error => { actionError.value = String(error) })
}
function resizeSidebar(event: PointerEvent) {
  const handle = event.currentTarget as HTMLElement
  handle.setPointerCapture(event.pointerId)
  const move = (moveEvent: PointerEvent) => { sidebarWidth.value = Math.min(300, Math.max(168, moveEvent.clientX)) }
  const stop = () => { handle.removeEventListener('pointermove', move); handle.removeEventListener('pointerup', stop); handle.removeEventListener('pointercancel', stop) }
  handle.addEventListener('pointermove', move); handle.addEventListener('pointerup', stop); handle.addEventListener('pointercancel', stop)
}
onMounted(async () => {
  updateTheme(); darkQuery.addEventListener('change', updateTheme)
  if (!isPopover) window.addEventListener('keydown', keydown)
  scheduleClock()
  if (isDesktop) menuListeners.push(await getCurrentWindow().listen<boolean>('window-visibility', event => {
    if (!event.payload && windowVisible.value && page.value !== 'settings') hiddenScroll = pageContent.value?.scrollTop ?? 0
    windowVisible.value = event.payload
  }))
  if (isDesktop && !isPopover) menuListeners.push(await getCurrentWindow().listen('close-active-view', closeActiveView))
  unlisten = await initialize(isPopover).catch(error => { actionError.value = String(error); return undefined })
  if (isDesktop && !isPopover) {
    menuListeners.push(await listen<Page>('navigate', event => navigate(event.payload)))
    menuListeners.push(await getCurrentWindow().listen<UsageService>('open-quota', event => {
      preferredService.value = event.payload
      quotaChartScroll = 0
      navigate('quota')
      pageContent.value?.scrollTo(0, 0)
    }))
    menuListeners.push(await getCurrentWindow().listen('check-updates', openUpdates))
    menuListeners.push(await listen('refresh-usage', () => { if (isUsage.value) void refreshUsage() }))
  }
})
onBeforeUnmount(() => { clearTimeout(clock); unlisten?.(); menuListeners.forEach(unsubscribe => unsubscribe()); darkQuery.removeEventListener('change', updateTheme); window.removeEventListener('keydown', keydown) })
</script>
<template>
  <TrayPopover v-if="isPopover" :state="viewState" :now="now" />
  <div v-else class="app-shell" :class="{ 'no-animation': !viewState.settings.animations }" :style="{ '--sidebar-width': `${sidebarWidth}px` }">
    <aside class="sidebar">
      <div class="app-name"><img :src="appIcon" alt="" />Codex Quota</div>
      <nav :aria-label="t('主导航')">
        <SlidingSelection v-slot="{ highlight }" vertical :selection="page">
          <component :is="highlight ? 'span' : 'button'" v-for="item in navigation" :key="item.id" class="nav-item" :data-selected="page === item.id"
            :aria-current="!highlight && page === item.id ? 'page' : undefined" @click="navigate(item.id)">
            <component :is="item.icon" :size="17" :stroke-width="1.6" />
            <span>{{ t(item.label) }}</span>
          </component>
          <component :is="highlight ? 'span' : 'button'" class="nav-item settings-nav" :data-selected="page === 'settings'"
            :aria-current="!highlight && page === 'settings' ? 'page' : undefined"
            :aria-expanded="settingsExpanded" :aria-controls="highlight ? undefined : 'settings-sections'"
            @click="settingsExpanded ? settingsExpanded = false : navigate('settings')">
            <SettingsIcon :size="17" :stroke-width="1.6" /><span>{{ t('设置') }}</span>
            <ChevronRight class="settings-chevron" :size="14" aria-hidden="true" />
          </component>
        </SlidingSelection>
        <div id="settings-sections" class="settings-sections" :inert="!settingsExpanded">
          <div>
            <SlidingSelection v-slot="{ highlight }" vertical :selection="settingsSection" class="settings-options" role="radiogroup" :aria-label="t('设置')">
              <component :is="highlight ? 'span' : 'label'" v-for="(label, id) in settingsSections" :key="id" class="nav-item settings-option" :data-selected="settingsSection === id">
                <input v-if="!highlight" v-model="settingsSection" class="sr-only" type="radio" name="settings-section" :value="id" />{{ t(label) }}
              </component>
            </SlidingSelection>
          </div>
        </div>
      </nav>
      <div class="sidebar-bottom">
        <button v-if="updateLabel" class="nav-item sidebar-update" @click="openUpdates">
          <Download v-if="snapshot.update.status === 'available'" :size="16" />
          <RefreshCw v-else :size="15" :class="{ spinning: snapshot.update.status !== 'installError' }" />
          {{ updateLabel }}
        </button>
        <div v-if="todayItems.length" class="today-summary"><h2 :title="serviceName(pageService)">{{ t('今日 · {service}', { service: pageService === 'all' ? t('全部') : serviceName(pageService) }) }}</h2><div v-for="item in todayItems" :key="item.key" :title="todayAvailable ? item.title : t('尚未读取本机日志')"><span>{{ item.label }}</span><strong>{{ todayAvailable ? item.value : '—' }}</strong></div></div><span v-if="isPreview" class="preview-label">{{ t('离线预览 · 示例数据') }}</span></div><div class="sidebar-resize" role="separator" :aria-label="t('调整侧栏宽度')" aria-orientation="vertical" tabindex="0" :aria-valuenow="sidebarWidth" :aria-valuemin="168" :aria-valuemax="300" @pointerdown="resizeSidebar" @keydown.left.prevent="sidebarWidth = Math.max(168, sidebarWidth - 8)" @keydown.right.prevent="sidebarWidth = Math.min(300, sidebarWidth + 8)" /></aside>
    <main class="main-panel">
      <header class="page-header">
        <h1>{{ title }}</h1>
        <ServiceFilter v-if="page !== 'settings' && pageServices.length > 1" v-model="preferredService" />
        <div id="page-tools" />
        <Button v-if="isUsage" variant="outline" size="sm" class="usage-refresh" :aria-label="t('刷新本机用量')" :title="snapshot.usage.scannedAt === null ? undefined : t('上次扫描：{date}', { date: dateText(snapshot.usage.scannedAt, true) })" :disabled="snapshot.usage.refreshing || !isDesktop && !isPreview" @click="refreshUsage">
          <RefreshCw :size="14" :class="{ spinning: snapshot.usage.refreshing }" /><span>{{ usageRefreshLabel }}</span>
        </Button>
      </header>
      <div v-if="!isDesktop && !isPreview" class="notice browser-notice">{{ t('浏览器无法访问本机用量。请启动桌面应用。') }} <a href="?preview">{{ t('查看离线预览') }}</a></div>
      <div v-if="snapshot.error" class="notice warning app-notice" role="alert">{{ backendText(snapshot.error) }}</div>
      <div v-if="actionError" class="notice warning app-notice" role="alert"><span>{{ backendText(actionError) }}</span><button :aria-label="t('关闭提示')" @click="actionError = null"><X :size="14" /></button></div>
      <div ref="pageContent" class="page-content" :class="{ 'table-content': page === 'details' }" :aria-busy="isDesktop && !connected">
        <UsagePanel v-if="isUsage && windowVisible" :state="viewState" :page :clock="usageClock" @navigate="navigate" @ready="restoreScroll" @show-range="showRange" />
        <div v-else-if="page === 'quota' && !monitoredServices.length" class="empty-state">
          {{ t('暂无额度数据') }}
          <button class="text-link" @click="settingsSection = 'monitoring'; navigate('settings')">{{ t('监测与通知') }}</button>
        </div>
        <QuotaPanel v-else-if="page === 'quota' && windowVisible" :selected-service="pageService" v-model:period="quotaPeriod" :state="viewState" :now @navigate="navigate" @vue:mounted="restoreScroll" />
        <SettingsPanel v-else-if="page === 'settings'" :section="settingsSection" :state="viewState" :now />
      </div>
    </main>
    <UpdateResultDialog />
    <InstalledReleaseNotesDialog />
    <NotificationGuide />
  </div>
</template>

import { computed, shallowRef } from 'vue'
import { useLocalStorage } from '@vueuse/core'
import { invoke, isTauri } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import type { AppSnapshot, MinuteUsage, NotificationStatus, Settings, UsageSyncSchedule } from '@/types'
import { emptySnapshot, previewSnapshot } from './preview'

export const isDesktop = isTauri()
export const isPreview = !isDesktop && (
  document.documentElement.hasAttribute('data-quota-preview') || new URLSearchParams(location.search).has('preview')
)
const previewLanguage = isPreview ? useLocalStorage<Settings['language']>('preview.language', 'system', {
  writeDefaults: false,
  serializer: { read: value => value === 'en' || value === 'zh-CN' ? value : 'system', write: value => value },
}) : null
const initial = isPreview ? previewSnapshot(new URLSearchParams(location.search).get('scan')) : emptySnapshot()
if (previewLanguage) initial.settings.language = previewLanguage.value
export const snapshot = shallowRef<AppSnapshot>(initial)
export const usageSyncRows = shallowRef<MinuteUsage[]>([])
export const actionError = shallowRef<string | null>(null)
export const manualUpdateCheck = shallowRef(false)
export const connected = shallowRef(isPreview)
export const settings = computed(() => snapshot.value.settings)
export const notificationStatus = shallowRef<NotificationStatus | null>(null)
export const notificationGuideOpen = shallowRef(false)

type UsageDetails = Pick<AppSnapshot['usage'], 'records' | 'projectRoots' | 'sessionTitles' | 'codexThreadParents'>
type DesktopSnapshot = Omit<AppSnapshot, 'usage'> & {
  usage: Omit<AppSnapshot['usage'], keyof UsageDetails> & { revision: number }
}
let latestState: DesktopSnapshot | undefined
let usageRequest: { revision: number; result: Promise<UsageDetails> } | undefined
let syncRequest: { version: number; result: Promise<MinuteUsage[]> } | undefined

async function applySnapshot(state: DesktopSnapshot) {
  const { revision, ...usage } = state.usage
  if (latestState && (revision < latestState.usage.revision || state.usageSync.version < latestState.usageSync.version)) return
  latestState = state
  if (usageRequest?.revision !== revision) {
    usageRequest = { revision, result: invoke<UsageDetails>('get_usage_details') }
  }
  if (syncRequest?.version !== state.usageSync.version) {
    syncRequest = { version: state.usageSync.version, result: state.usageSync.enabled ? invoke<MinuteUsage[]>('get_usage_sync_rows') : Promise.resolve([]) }
  }
  await Promise.all([usageRequest.result, syncRequest.result]).then(([details, rows]) => {
    if (latestState !== state) return
    usageSyncRows.value = rows
    snapshot.value = { ...state, usage: { ...usage, ...details } }
    connected.value = true
  }, error => {
    if (latestState !== state) return
    usageRequest = undefined
    syncRequest = undefined
    actionError.value = String(error)
  })
}

export async function initialize() {
  if (!isDesktop) return
  const unlisten = await listen<DesktopSnapshot>('app-state', event => applySnapshot(event.payload))
  await execute('get_snapshot')
  const preferences = snapshot.value.settings
  if (preferences.monitoringEnabled && (preferences.recoveryNotifications || preferences.lowQuotaNotifications || preferences.resetCreditReminders || preferences.quotaResetReminders || preferences.announcementNotifications) || preferences.antigravityEnabled && preferences.antigravityAnnouncementNotifications) {
    await requestNotificationsIfNeeded()
  }
  return unlisten
}
export async function execute(command: string, args?: Record<string, unknown>) {
  actionError.value = null
  if (isPreview) {
    if (command === 'save_settings') {
      const settings = args?.settings as Settings
      if (previewLanguage) previewLanguage.value = settings.language
      const sourceChanged = settings.antigravitySource !== snapshot.value.settings.antigravitySource
      const antigravity = sourceChanged
        ? (settings.antigravitySource === 'cli' ? previewSnapshot() : emptySnapshot()).antigravity
        : snapshot.value.antigravity
      snapshot.value = { ...snapshot.value, settings, antigravity }
    }
    else if (command === 'save_prices') {
      const prices = args?.prices as AppSnapshot['prices']
      snapshot.value = { ...snapshot.value, prices: [...snapshot.value.prices.filter(price => !prices.some(updated => updated.service === price.service && updated.model === price.model)), ...prices] }
    }
    else if (command === 'reset_price') { const original = previewSnapshot().prices.find(price => price.service === args?.service && price.model === args?.model); snapshot.value = { ...snapshot.value, prices: [...snapshot.value.prices.filter(price => price.service !== args?.service || price.model !== args?.model), ...(original ? [original] : [])] } }
    else if (command === 'clear_history') snapshot.value = { ...snapshot.value, usage: { ...snapshot.value.usage, records: snapshot.value.usage.records.filter(record => record.service !== args?.service) } }
    else if (command === 'scan_usage') snapshot.value = { ...snapshot.value, usage: previewSnapshot().usage }
    else if (command === 'refresh_codex') snapshot.value = { ...snapshot.value, quota: { ...snapshot.value.quota, lastSuccess: Date.now() / 1000, error: null } }
    else if (command === 'cancel_update') snapshot.value = { ...snapshot.value, update: { ...snapshot.value.update, status: 'idle' } }
    else if (command === 'check_update') snapshot.value = { ...snapshot.value, update: { ...snapshot.value.update, status: 'current' } }
    else if (command === 'mark_notification_guide_shown') snapshot.value = { ...snapshot.value, notificationGuideShown: true }
    return
  }
  if (!isDesktop) { actionError.value = '请在 Codex Quota 桌面应用中操作。'; return }
  await invoke<DesktopSnapshot>(command, args).then(applySnapshot, error => { actionError.value = String(error) })
}
export async function systemCommand<T = void>(command: string, args?: Record<string, unknown>): Promise<T | undefined> {
  actionError.value = null
  if (isPreview) return undefined
  if (!isDesktop) { actionError.value = '请在 Codex Quota 桌面应用中操作。'; return undefined }
  return invoke<T>(command, args).catch(error => { actionError.value = String(error); return undefined })
}
export const changeSettings = (patch: Partial<Settings>) => execute('save_settings', { settings: { ...snapshot.value.settings, ...patch } })
export const chooseUsageSyncFolder = () => execute('choose_usage_sync_folder')
export const disableUsageSync = () => execute('disable_usage_sync')
export const saveUsageSyncSchedule = (schedule: UsageSyncSchedule, dailyTime: string) => execute('save_usage_sync_schedule', { schedule, dailyTime })
export const syncUsageNow = () => execute('sync_usage_now')
export const openExternal = (url: string) => systemCommand('open_external', { url })

export async function readNotificationStatus() {
  if (!isDesktop) return
  const status = await systemCommand<NotificationStatus>('notification_permission')
  notificationStatus.value = status ?? null
  return status
}

// Startup, reminder switches and the test button share the same first-authorization flow.
export async function requestNotificationsIfNeeded() {
  const before = await readNotificationStatus()
  if (before?.permission !== 'prompt') return
  const status = await systemCommand<NotificationStatus>('request_notification_permission')
  if (!status) return
  notificationStatus.value = status
  if (status.permission === 'granted' && status.alertStyle !== 'persistent' && !snapshot.value.notificationGuideShown) {
    notificationGuideOpen.value = true
  }
}

export async function checkForUpdates() {
  manualUpdateCheck.value = true
  snapshot.value = { ...snapshot.value, update: { ...snapshot.value.update, status: 'checking' } }
  await execute('check_update')
  if (actionError.value) manualUpdateCheck.value = false
}
export async function cancelUpdate() {
  manualUpdateCheck.value = false
  await execute('cancel_update')
}

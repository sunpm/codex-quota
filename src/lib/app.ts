import { computed, shallowRef } from 'vue'
import { useLocalStorage } from '@vueuse/core'
import { invoke, isTauri } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import type { AppSnapshot, NotificationStatus, Settings } from '@/types'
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
export const actionError = shallowRef<string | null>(null)
export const updateDialogOpen = shallowRef(false)
export const connected = shallowRef(isPreview)
export const settings = computed(() => snapshot.value.settings)
export const notificationStatus = shallowRef<NotificationStatus | null>(null)
export const notificationGuideOpen = shallowRef(false)

type UsageDetails = Pick<AppSnapshot['usage'], 'records' | 'projectRoots' | 'sessionTitles' | 'codexThreadParents' | 'localCodexThreads'>
type DesktopSnapshot = Omit<AppSnapshot, 'usage'> & {
  usage: Omit<AppSnapshot['usage'], keyof UsageDetails> & { revision: number }
}
export const windowVisible = shallowRef(true)
export const usageRevision = shallowRef(-1)

function applySnapshot(state: DesktopSnapshot) {
  const { revision, ...usage } = state.usage
  if (revision < usageRevision.value) return
  usageRevision.value = revision
  snapshot.value = { ...state, usage: { ...initial.usage, ...usage } }
  connected.value = true
}

export async function initialize(isPopover: boolean) {
  if (!isDesktop) return
  const unlisten = await listen<DesktopSnapshot>('app-state', event => applySnapshot(event.payload))
  await execute('get_snapshot')
  if (isPopover) return unlisten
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
      if (prices.some(price => /(?:^|[^a-z0-9])(claude|anthropic)(?:$|[^a-z0-9])/i.test(price.model))) {
        actionError.value = '不支持此模型。'
        return
      }
      snapshot.value = { ...snapshot.value, prices: [...snapshot.value.prices.filter(price => !prices.some(updated => updated.service === price.service && updated.model === price.model)), ...prices] }
    }
    else if (command === 'reset_price') { const original = previewSnapshot().prices.find(price => price.service === args?.service && price.model === args?.model); snapshot.value = { ...snapshot.value, prices: [...snapshot.value.prices.filter(price => price.service !== args?.service || price.model !== args?.model), ...(original ? [original] : [])] } }
    else if (command === 'clear_history') snapshot.value = { ...snapshot.value, usage: { ...snapshot.value.usage, records: snapshot.value.usage.records.filter(record => record.service !== args?.service) } }
    else if (command === 'scan_usage') snapshot.value = { ...snapshot.value, usage: previewSnapshot().usage }
    else if (command === 'refresh_codex') {
      const now = Date.now() / 1000
      const quota = { ...snapshot.value.quota, lastSuccess: now, error: null, retry: null }
      const first = quota.windows[0]
      if (first?.resetsAt && first.resetsAt <= now && first.durationMinutes) {
        const window = { ...first, resetsAt: now + first.durationMinutes * 60, usedPercent: 3 }
        const points = quota.history[first.id].points
        const reading = { date: now, usedPercent: window.usedPercent, resetsAt: window.resetsAt, segment: points.at(-1)!.segment + 1 }
        quota.windows = [window, ...quota.windows.slice(1)]
        quota.history = { ...quota.history, [first.id]: { window, points: [...points, reading] } }
      }
      snapshot.value = { ...snapshot.value, quota }
    }
    else if (command === 'cancel_update') snapshot.value = { ...snapshot.value, update: { ...snapshot.value.update, status: 'idle' } }
    else if (command === 'check_update') snapshot.value = { ...snapshot.value, update: { ...snapshot.value.update, status: 'current' } }
    else if (command === 'mark_notification_guide_shown') snapshot.value = { ...snapshot.value, notificationGuideShown: true }
    return
  }
  if (!isDesktop) { actionError.value = '请在 Codex Quota 桌面应用中操作。'; return }
  await invoke<DesktopSnapshot>(command, args).then(applySnapshot, error => {
    if (command === 'check_update') {
      snapshot.value = { ...snapshot.value, update: { ...snapshot.value.update, status: 'error', error: String(error) } }
    } else {
      actionError.value = String(error)
    }
  })
}
export async function systemCommand<T = void>(command: string, args?: Record<string, unknown>): Promise<T | undefined> {
  actionError.value = null
  if (isPreview) return undefined
  if (!isDesktop) { actionError.value = '请在 Codex Quota 桌面应用中操作。'; return undefined }
  return invoke<T>(command, args).catch(error => { actionError.value = String(error); return undefined })
}
export const changeSettings = (patch: Partial<Settings>) => execute('save_settings', { settings: { ...snapshot.value.settings, ...patch } })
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

export const canCheckUpdate = computed(() => ['idle', 'current', 'error'].includes(snapshot.value.update.status))
export function openUpdates() {
  updateDialogOpen.value = isDesktop || isPreview
  if (canCheckUpdate.value) void execute('check_update')
}

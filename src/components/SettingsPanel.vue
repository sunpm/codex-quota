<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch } from 'vue'
import { backendText, quotaErrorText, locale, t, type LanguagePreference } from '@/lib/i18n'
import { useEventListener } from '@vueuse/core'
import SlidingSelection from './SlidingSelection.vue'
import { ArrowUpRight, Bell, ChevronDown, Database, Download, PanelTop, Settings2, Table2, Wallet } from '@lucide/vue'
import type { AppSnapshot, Settings, UsageService } from '@/types'
import { usageService } from '@/lib/usage-filters'
import { privateSession } from '@/lib/privacy'
import { dateText, serviceName } from '@/lib/usage'
import { actionError, cancelUpdate, changeSettings, checkForUpdates, execute, isPreview, notificationGuideOpen, notificationStatus, openExternal, readNotificationStatus, requestNotificationsIfNeeded, systemCommand } from '@/lib/app'
import { Button } from '@/components/ui/button'
import { Switch } from '@/components/ui/switch'
import { Checkbox } from '@/components/ui/checkbox'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { Popover, PopoverAnchor, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import AppDialogContent from './AppDialogContent.vue'
import { Dialog, DialogHeader, DialogTitle, DialogDescription } from '@/components/ui/dialog'
import PricingDialog from './PricingDialog.vue'
import DetailColumnsMenu from './DetailColumnsMenu.vue'
import ReleaseNotes from './ReleaseNotes.vue'
import ReminderSchedule from './ReminderSchedule.vue'

const sections = [
  { id: 'general', label: '通用' },
  { id: 'monitoring', label: '监测与通知' },
  { id: 'usage', label: '用量与定价' },
] as const
const section = defineModel<string>('section', { required: true })
const props = defineProps<{ state: AppSnapshot }>()
const recordCount = computed(() => props.state.usage.recordCount ?? props.state.usage.records.length)
const language = computed({
  get: () => props.state.settings.language,
  set: (value: LanguagePreference) => { void changeSettings({ language: value }) },
})
const quotaSource = computed({
  get: () => props.state.settings.antigravitySource,
  set: (value: Settings['antigravitySource']) => { void changeSettings({ antigravitySource: value }) },
})
const intervalOpen = ref(false)
const intervalDraft = ref(props.state.settings.refreshInterval)
const intervalSelection = ref<string | number>(props.state.settings.refreshInterval)
const thresholdFields = [
  { key: 'fiveHour', label: '5 小时剩余（%）' },
  { key: 'weekly', label: '7 天剩余（%）' },
  { key: 'other', label: '其他窗口剩余（%）' },
] as const
const visibleThresholds = computed(() => thresholdFields.filter(({ key }) => key !== 'other'
  || props.state.quota.windows.some(window => window.durationMinutes !== 300 && window.durationMinutes !== 10080)))
const thresholdDraft = ref({ ...props.state.settings.lowQuotaThresholds })
const thresholdsChanged = computed(() => visibleThresholds.value.some(({ key }) => thresholdDraft.value[key] !== props.state.settings.lowQuotaThresholds[key]))
function saveThresholds() {
  const lowQuotaThresholds = { ...props.state.settings.lowQuotaThresholds }
  for (const { key } of visibleThresholds.value) lowQuotaThresholds[key] = thresholdDraft.value[key]
  return changeSettings({ lowQuotaThresholds })
}
const pricingOpen = ref(false)
const clearOpen = ref(false)
const historyService = ref<UsageService>(usageService.value === 'antigravity' ? 'antigravity' : 'codex')
type ImportResult = { importedRecords: number; skippedSessions: string[]; warnings: string[] }
const importResult = ref<ImportResult | null>(null)
const importing = ref(false)
async function importFolder() {
  importing.value = true
  const result = await systemCommand<ImportResult | null>('import_antigravity_folder')
  if (result !== null) importResult.value = result ?? null
  importing.value = false
}
const intervals = [{ value: 30, label: '30 秒' }, { value: 60, label: '1 分钟' }, { value: 120, label: '2 分钟' }, { value: 300, label: '5 分钟' }, { value: 600, label: '10 分钟' }, { value: 1800, label: '30 分钟' }] as const
const metrics = [{ value: 'tokens', label: 'Token' }, { value: 'cost', label: '估算费用' }, { value: 'records', label: '用量记录数' }, { value: 'hitRate', label: '缓存命中率' }] as const
const selectedMetrics = computed(() => metrics
  .filter(item => props.state.settings.todayMetrics.includes(item.value))
  .map(item => t(item.label))
  .join(locale.value === 'en' ? ', ' : '、') || t('不显示'))
const permissionText = computed(() => {
  const status = notificationStatus.value
  if (isPreview) return t('离线预览')
  if (!status) return t('无法确认通知权限')
  if (status.permission === 'system') return t('由系统管理')
  if (status.permission === 'denied') return t('通知未获允许，请在系统设置中开启')
  if (status.permission === 'prompt') return t('尚未允许系统通知')
  return { persistent: t('持久通知已开启，提醒保留到手动关闭'), banner: t('临时横幅，提醒会自动消失'), disabled: t('已允许通知，未开启桌面提醒'), unknown: t('已允许通知，无法确认提醒样式') }[status.alertStyle]
})
async function testNotification() {
  await requestNotificationsIfNeeded()
  if (actionError.value) return
  await systemCommand('test_notification')
  if (!actionError.value) await readNotificationStatus()
}
useEventListener(window, 'focus', readNotificationStatus)
onMounted(readNotificationStatus)
async function selectInterval(value: string) {
  intervalSelection.value = value
  if (value === 'custom') { intervalDraft.value = props.state.settings.refreshInterval; intervalOpen.value = true }
  else await changeSettings({ refreshInterval: Number(value) })
  // Let NativeSelect receive the action value before restoring the saved interval.
  await nextTick()
  intervalSelection.value = props.state.settings.refreshInterval
}
async function saveInterval() { if (Number.isInteger(intervalDraft.value) && intervalDraft.value >= 30) { await changeSettings({ refreshInterval: intervalDraft.value }); if (!actionError.value) intervalOpen.value = false } }
function selectMany(key: 'todayMetrics' | 'detailColumns', value: string, checked: boolean | 'indeterminate') {
  const selected = props.state.settings[key].filter(item => item !== value)
  if (checked === true) selected.push(value)
  void changeSettings({ [key]: selected })
}
async function notifications(key: keyof Settings, value: boolean) {
  await changeSettings({ [key]: value })
  if (value && !actionError.value) await requestNotificationsIfNeeded()
}
watch(() => props.state.settings.refreshInterval, value => { intervalSelection.value = value })
for (const { key } of thresholdFields) {
  watch(() => props.state.settings.lowQuotaThresholds[key], value => { thresholdDraft.value[key] = value })
}
</script>
<template>
  <div class="settings-page">
    <Teleport defer to="#page-tools">
      <SlidingSelection v-slot="{ highlight }" class="segmented" :selection="section" role="group" :aria-label="t('设置')">
        <component :is="highlight ? 'span' : 'label'" v-for="item in sections" :key="item.id" class="segment-option" :data-selected="section === item.id">
          <input v-if="!highlight" v-model="section" class="sr-only" type="radio" name="settings-section" :value="item.id" />{{ t(item.label) }}
        </component>
      </SlidingSelection>
    </Teleport>

    <template v-if="section === 'general'">
      <section class="surface settings-section"><h2><Settings2 />{{ t('应用偏好') }}</h2>
        <div class="setting-row">
          <label for="language">{{ t('语言') }}</label>
          <NativeSelect id="language" v-model="language">
            <NativeSelectOption value="system">{{ t('跟随系统') }}</NativeSelectOption>
            <NativeSelectOption value="zh-CN" lang="zh-CN">简体中文</NativeSelectOption>
            <NativeSelectOption value="en" lang="en">English</NativeSelectOption>
          </NativeSelect>
        </div>
        <div class="setting-row"><label for="refresh-interval">{{ t('刷新间隔') }}</label><Popover v-model:open="intervalOpen"><PopoverAnchor as-child><NativeSelect id="refresh-interval" :model-value="intervalSelection" @change="selectInterval(($event.target as HTMLSelectElement).value)"><NativeSelectOption v-for="item in intervals" :key="item.value" :value="item.value">{{ t(item.label) }}</NativeSelectOption><NativeSelectOption v-if="!intervals.some(item => item.value === state.settings.refreshInterval)" :value="state.settings.refreshInterval">{{ t('{count} 秒', { count: state.settings.refreshInterval }) }}</NativeSelectOption><NativeSelectOption value="custom">{{ t('自定义…') }}</NativeSelectOption></NativeSelect></PopoverAnchor><PopoverContent class="interval-popover" align="end"><form @submit.prevent="saveInterval"><label class="field" for="custom-interval">{{ t('刷新间隔（秒）') }}<input id="custom-interval" v-model.number="intervalDraft" type="number" min="30" step="1" required autofocus /></label><p class="muted">{{ t('最低 30 秒') }}</p><div class="dialog-actions"><Button size="sm" type="button" variant="outline" @click="intervalOpen = false">{{ t('取消') }}</Button><Button size="sm" type="submit">{{ t('保存') }}</Button></div></form></PopoverContent></Popover></div>
        <div class="setting-row">
          <label for="privacy">{{ t('隐私模式') }}</label>
          <Switch id="privacy" :model-value="state.settings.privacyMode" @update:model-value="changeSettings({ privacyMode: $event })" />
        </div>
        <template v-if="state.platform === 'macos' || isPreview">
          <div class="setting-row">
            <label for="hide-dock-on-close">{{ t('关闭窗口后隐藏程序坞图标') }}</label>
            <Switch id="hide-dock-on-close" :model-value="state.settings.hideDockOnClose" @update:model-value="changeSettings({ hideDockOnClose: $event })" />
          </div>
          <div class="setting-row">
            <label for="cmd-q-closes-window">{{ t('⌘Q 仅关闭窗口') }}</label>
            <Switch id="cmd-q-closes-window" :model-value="state.settings.cmdQClosesWindow" @update:model-value="changeSettings({ cmdQClosesWindow: $event })" />
          </div>
        </template>
        <div class="setting-row"><span id="autostart-label">{{ t('登录时启动') }}</span><Switch id="autostart" aria-labelledby="autostart-label" :model-value="state.settings.launchAtLogin" @update:model-value="changeSettings({ launchAtLogin: $event })" /></div>
        <div class="setting-row"><span id="animations-label" :title="t('控制数字、图表与界面过渡动画，遵循系统减少动态效果设置。')">{{ t('动画特性') }}</span><Switch id="animations" aria-labelledby="animations-label" :model-value="state.settings.animations" @update:model-value="changeSettings({ animations: $event })" /></div>
      </section>
      <section class="surface settings-section">
        <h2><PanelTop />{{ state.platform === 'windows' ? t('系统托盘') : t('菜单栏') }}</h2>
        <div class="setting-row"><span id="show-tray-label">{{ state.platform === 'windows' ? t('系统托盘显示 Codex') : t('菜单栏显示 Codex') }}</span><Switch id="show-tray" aria-labelledby="show-tray-label" :model-value="state.settings.showTray" @update:model-value="changeSettings({ showTray: $event })" /></div>
        <div class="setting-row"><span id="antigravity-tray-label">{{ state.platform === 'windows' ? t('系统托盘显示 Antigravity') : t('菜单栏显示 Antigravity') }}</span><Switch aria-labelledby="antigravity-tray-label" :model-value="state.settings.antigravityShowTray" @update:model-value="changeSettings({ antigravityShowTray: $event })" /></div>
      </section>
      <section class="surface settings-section"><div class="section-heading"><h2><Download />{{ t('软件更新') }} <span class="version">{{ state.version }}</span></h2><div class="setting-actions"><Button v-if="state.update.status === 'checking'" variant="outline" size="sm" @click="cancelUpdate">{{ t('取消检查') }}</Button><Button v-else-if="state.update.status === 'downloading'" variant="outline" size="sm" @click="cancelUpdate">{{ t('取消下载') }}</Button><Button v-else variant="outline" size="sm" :disabled="state.update.status === 'installing'" @click="checkForUpdates">{{ t('检查更新') }}</Button><Button v-if="state.update.canInstall" size="sm" variant="outline" :disabled="['downloading', 'installing'].includes(state.update.status)" @click="execute('install_update')">{{ t('下载并安装…') }}</Button></div></div><div class="update-status"><button class="text-link" @click="openExternal('https://github.com/sunpm/codex-quota/releases')">{{ t('发布页') }} <ArrowUpRight :size="13" /></button><span :title="state.update.error ? backendText(state.update.error) : ''">{{ state.update.error ? backendText(state.update.error) : ({ idle: '', checking: t('正在检查…'), available: t('发现新版本 {version}', { version: state.update.version ?? '' }), current: t('已是最新版本'), downloading: t('正在下载{progress}', { progress: state.update.progress != null ? ` ${Math.round(state.update.progress)}%` : '' }), installing: t('正在安装…'), error: t('检查失败') }[state.update.status]) }}</span></div><div v-if="state.update.status === 'downloading'" class="download-track"><div :style="{ width: `${state.update.progress ?? 0}%` }" /></div><div v-if="state.update.version && state.update.notes" class="release-notes"><ReleaseNotes :notes="state.update.notes" /></div><div class="setting-row update-toggle"><span id="auto-update-label">{{ t('自动检查更新') }}</span><Switch id="auto-update" aria-labelledby="auto-update-label" :model-value="state.settings.automaticUpdates" @update:model-value="changeSettings({ automaticUpdates: $event })" /></div></section>
    </template>

    <template v-else-if="section === 'monitoring'">
      <section class="surface settings-section">
        <div class="section-heading"><h2 id="monitoring-label"><span class="service-icon codex-icon" aria-hidden="true" />{{ t('Codex 额度监测') }}</h2><Switch id="monitoring" aria-labelledby="monitoring-label" :model-value="state.settings.monitoringEnabled" @update:model-value="changeSettings({ monitoringEnabled: $event })" /></div>
        <fieldset class="dependent-settings" aria-labelledby="monitoring-label" :disabled="!state.settings.monitoringEnabled">
          <div class="setting-group">
            <div class="setting-row"><span id="recovery-label">{{ t('额度恢复时通知') }}</span><Switch id="recovery" aria-labelledby="recovery-label" :model-value="state.settings.recoveryNotifications" :disabled="!state.settings.monitoringEnabled" @update:model-value="notifications('recoveryNotifications', $event)" /></div>
          </div>
          <div class="setting-group">
            <div class="setting-row"><span id="low-quota-label">{{ t('低额度提醒') }}</span><Switch id="low-quota" aria-labelledby="low-quota-label" :model-value="state.settings.lowQuotaNotifications" :disabled="!state.settings.monitoringEnabled" @update:model-value="notifications('lowQuotaNotifications', $event)" /></div>
            <fieldset v-if="state.settings.lowQuotaNotifications" class="dependent-settings" aria-labelledby="low-quota-label">
              <form class="setting-row low-quota-setting" @submit.prevent="saveThresholds">
                <label v-for="field in visibleThresholds" :key="field.key">
                  {{ t(field.label) }}
                  <input v-model.number="thresholdDraft[field.key]" type="number" min="1" max="99" step="1" required />
                </label>
                <Button type="submit" variant="outline" :disabled="!state.settings.monitoringEnabled || !thresholdsChanged">{{ t('保存') }}</Button>
              </form>
            </fieldset>
          </div>
          <div class="setting-group">
            <div class="setting-row"><span id="credits-label">{{ t('重置卡到期前提醒') }}</span><Switch id="credits" aria-labelledby="credits-label" :model-value="state.settings.resetCreditReminders" :disabled="!state.settings.monitoringEnabled" @update:model-value="notifications('resetCreditReminders', $event)" /></div>
            <fieldset v-if="state.settings.resetCreditReminders" class="dependent-settings" aria-labelledby="credits-label">
              <ReminderSchedule id="credits-reminder" labelledby="credits-label" :minutes="state.settings.resetCreditReminderMinutes" setting="resetCreditReminderMinutes" :disabled="!state.settings.monitoringEnabled" />
            </fieldset>
          </div>
          <div class="setting-group">
            <div class="setting-row"><span id="quota-reset-label">{{ t('额度重置前提醒') }}</span><Switch id="quota-reset" aria-labelledby="quota-reset-label" :model-value="state.settings.quotaResetReminders" :disabled="!state.settings.monitoringEnabled" @update:model-value="notifications('quotaResetReminders', $event)" /></div>
            <fieldset v-if="state.settings.quotaResetReminders" class="dependent-settings" aria-labelledby="quota-reset-label">
              <ReminderSchedule id="quota-reset-reminder" labelledby="quota-reset-label" :minutes="state.settings.quotaResetReminderMinutes" setting="quotaResetReminderMinutes" :disabled="!state.settings.monitoringEnabled" />
              <p class="muted reminder-note">{{ t('仅提醒未用完的额度；提前时间须短于额度周期。') }}</p>
            </fieldset>
          </div>
          <div class="setting-group">
            <div class="setting-row"><span id="announcement-notifications-label">{{ t('Codex 重置动态通知') }}</span><Switch id="announcement-notifications" aria-labelledby="announcement-notifications-label" :model-value="state.settings.announcementNotifications" :disabled="!state.settings.monitoringEnabled" @update:model-value="notifications('announcementNotifications', $event)" /></div>
          </div>
        </fieldset>
      </section>
      <section class="surface settings-section">
        <div class="section-heading"><h2 id="antigravity-monitoring-label"><img class="service-icon" src="../assets/antigravity.svg" alt="" />{{ t('Antigravity 额度监测') }}</h2><Switch id="antigravity-monitoring" aria-labelledby="antigravity-monitoring-label" :model-value="state.settings.antigravityEnabled" @update:model-value="changeSettings({ antigravityEnabled: $event })" /></div>
        <fieldset class="dependent-settings" aria-labelledby="antigravity-monitoring-label" :disabled="!state.settings.antigravityEnabled">
          <div class="setting-group">
            <div class="setting-row">
              <label for="antigravity-source">{{ t('额度来源') }}</label>
              <NativeSelect id="antigravity-source" v-model="quotaSource">
                <NativeSelectOption value="ide">Antigravity IDE</NativeSelectOption>
                <NativeSelectOption value="desktop">{{ t('Antigravity 桌面 App') }}</NativeSelectOption>
                <NativeSelectOption value="cli">Antigravity CLI</NativeSelectOption>
              </NativeSelect>
            </div>
            <div class="setting-row"><span id="antigravity-announcements-label">{{ t('Antigravity 重置动态通知') }}</span><Switch aria-labelledby="antigravity-announcements-label" :model-value="state.settings.antigravityAnnouncementNotifications" :disabled="!state.settings.antigravityEnabled" @update:model-value="notifications('antigravityAnnouncementNotifications', $event)" /></div>
            <div v-if="state.settings.antigravityEnabled && !state.antigravity.groups.length" class="antigravity-setup">
              <p class="notice" :class="{ warning: state.antigravity.error && !state.antigravity.refreshing }" role="status">{{ state.antigravity.refreshing ? t('正在读取额度…') : state.antigravity.error ? quotaErrorText(state.antigravity.error, state.antigravity.retrySeconds) : t('等待自动刷新') }}</p>
              <div class="setting-actions">
                <button class="text-link" @click="openExternal('https://github.com/sunpm/codex-quota/blob/main/docs/usage.md#antigravity-额度')">{{ t('使用说明') }} <ArrowUpRight :size="13" /></button>
                <Button variant="outline" size="sm" :disabled="state.antigravity.refreshing" @click="execute('refresh_antigravity')">{{ state.antigravity.refreshing ? t('读取中…') : t('重新读取') }}</Button>
              </div>
            </div>
          </div>
        </fieldset>
      </section>
      <section class="surface settings-section"><div class="section-heading"><h2><Bell />{{ t('系统通知') }}</h2><span>{{ permissionText }}</span></div><div class="setting-actions"><Button variant="outline" size="sm" :disabled="!(state.settings.monitoringEnabled && (state.settings.recoveryNotifications || state.settings.lowQuotaNotifications || state.settings.resetCreditReminders || state.settings.quotaResetReminders || state.settings.announcementNotifications) || state.settings.antigravityEnabled && state.settings.antigravityAnnouncementNotifications)" @click="testNotification">{{ t('测试通知') }}</Button><Button v-if="(isPreview || state.platform === 'macos') && notificationStatus?.alertStyle !== 'persistent'" variant="outline" size="sm" @click="notificationGuideOpen = true">{{ t('持久通知…') }}</Button><Button variant="outline" size="sm" @click="systemCommand('open_notification_settings')">{{ t('系统设置…') }}</Button></div></section>
    </template>

    <template v-else>
      <section class="surface settings-section"><h2><Table2 />{{ t('用量显示') }}</h2><div class="setting-row"><span>{{ t('侧栏今日用量') }}</span><Popover><PopoverTrigger as-child><Button variant="outline" size="sm" :aria-label="t('侧栏今日用量：{metrics}', { metrics: selectedMetrics })"><span class="metrics-label">{{ selectedMetrics }}</span><ChevronDown aria-hidden="true" /></Button></PopoverTrigger><PopoverContent class="choices-popover" align="end"><label v-for="item in metrics" :key="item.value" class="checkbox-row"><Checkbox :model-value="state.settings.todayMetrics.includes(item.value)" @update:model-value="selectMany('todayMetrics', item.value, $event)" />{{ t(item.label) }}</label></PopoverContent></Popover></div><div class="setting-row"><span>{{ t('明细可选列') }}</span><DetailColumnsMenu :selected="state.settings.detailColumns" /></div></section>
      <section class="surface settings-section"><div class="setting-row"><h2><Wallet />{{ t('模型定价') }}</h2><Button variant="outline" size="sm" @click="pricingOpen = true">{{ t('管理定价…') }}</Button></div></section>
      <section class="surface settings-section">
        <h2><Database />{{ t('用量历史') }}</h2>
        <div class="setting-actions">
          <NativeSelect v-model="historyService" :aria-label="t('历史服务')">
            <NativeSelectOption value="codex">Codex</NativeSelectOption>
            <NativeSelectOption value="antigravity">Antigravity</NativeSelectOption>
          </NativeSelect>
          <Button v-if="historyService === 'antigravity'" variant="outline" size="sm" :disabled="importing || state.usage.refreshing || isPreview" :title="isPreview ? backendText('请在 Codex Quota 桌面应用中操作。') : undefined" @click="importFolder">{{ t('从目录导入…') }}</Button>
          <Button variant="outline" size="sm" :disabled="state.usage.refreshing || importing" @click="execute('scan_usage', { rescan: true, service: historyService })">{{ t('重新扫描 {service}', { service: serviceName(historyService) }) }}</Button>
          <Button variant="outline" size="sm" @click="clearOpen = true">{{ t('清除已保存历史…') }}</Button>
        </div>
        <div v-if="historyService === 'antigravity' && importResult" class="usage-scan-result" role="status">
          <p v-if="importResult.importedRecords">{{ t('已导入 {count} 条记录', { count: importResult.importedRecords.toLocaleString(locale) }) }}</p>
          <details v-if="importResult.skippedSessions.length" class="import-overlaps">
            <summary>{{ t('已跳过 {count} 个重叠会话', { count: importResult.skippedSessions.length.toLocaleString(locale) }) }}</summary>
            <ul><li v-for="session in importResult.skippedSessions" :key="session"><code>{{ state.settings.privacyMode ? privateSession('antigravity', session) : session }}</code></li></ul>
          </details>
          <p v-if="!importResult.importedRecords && !importResult.skippedSessions.length && !importResult.warnings.length">{{ t('未找到支持的用量记录。') }}</p>
          <ul v-if="importResult.warnings.length" class="usage-scan-warnings"><li v-for="warning in importResult.warnings" :key="warning">{{ backendText(warning) }}</li></ul>
        </div>
        <details class="usage-scan">
          <summary>{{ t('最近扫描结果（Codex 与 Antigravity）') }}</summary>
          <div class="usage-scan-result" role="status">
            <p v-if="state.usage.refreshing">{{ t('正在扫描…') }}</p>
            <ul v-else-if="state.usage.warnings.length" class="usage-scan-warnings">
              <li v-for="warning in state.usage.warnings" :key="warning">{{ backendText(warning) }}</li>
            </ul>
            <p v-else-if="state.usage.scannedAt === null">{{ t('尚未读取本机日志') }}</p>
            <p v-else-if="!recordCount">{{ t('未找到支持的用量记录。') }}</p>
            <p v-else>{{ t('扫描未报告问题。') }}</p>
            <template v-if="state.usage.scannedAt !== null">
              <p class="muted">{{ t('上次完成的扫描：{date} · 读取文件数：{count}', { date: dateText(state.usage.scannedAt, true), count: state.usage.fileCount.toLocaleString(locale) }) }}</p>
              <p v-if="!state.usage.refreshing && state.usage.warnings.length">{{ t('已计入统计的用量记录：{count}', { count: recordCount.toLocaleString(locale) }) }}</p>
            </template>
          </div>
        </details>
      </section>
    </template>
    <PricingDialog v-model:open="pricingOpen" :state="state" />
    <Dialog v-model:open="clearOpen"><AppDialogContent><DialogHeader><DialogTitle>{{ t('清除已保存历史？') }}</DialogTitle><DialogDescription>{{ historyService === 'antigravity' ? t('只清除本应用保存的 Antigravity 用量历史（含未纳入统计的旧版记录），其他服务历史不受影响。源日志保持不变，随后重新采集仍在本机的记录。') : t('只清除本应用保存的 Codex 用量历史，其他服务历史不受影响。源日志保持不变，随后重新采集仍在本机的记录。') }}</DialogDescription></DialogHeader><div class="dialog-actions"><Button variant="outline" @click="clearOpen = false">{{ t('取消') }}</Button><Button variant="destructive" @click="execute('clear_history', { service: historyService }).then(() => { if (!actionError) clearOpen = false })">{{ t('清除历史') }}</Button></div></AppDialogContent></Dialog>

  </div>
</template>

<style scoped>
.metrics-label { white-space: normal; text-align: left; }
.low-quota-setting { justify-content: flex-start; flex-wrap: wrap; gap: 8px 12px; }
.low-quota-setting label { display: inline-flex; align-items: center; gap: 6px; }
.low-quota-setting input { width: 70px; font-variant-numeric: tabular-nums; }
.release-notes { white-space: normal; }
.antigravity-setup { display: grid; gap: 8px; }
.reminder-note { font-size: 12px; }
</style>

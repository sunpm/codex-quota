<script setup lang="ts">
import { computed } from 'vue'
import type { UsageSyncSchedule, UsageSyncState } from '@/types'
import { chooseUsageSyncFolder, disableUsageSync, saveUsageSyncSchedule, syncUsageNow } from '@/lib/app'
import { reconcileScopeFilters } from '@/lib/usage-filters'
import { backendText, locale, t } from '@/lib/i18n'
import { Button } from './ui/button'
import { Switch } from './ui/switch'
import { NativeSelect, NativeSelectOption } from './ui/native-select'

const props = defineProps<{ state: UsageSyncState }>()
const schedules = [
  ['5m', '每 5 分钟'], ['15m', '每 15 分钟'], ['30m', '每 30 分钟'],
  ['hourly', '每小时'], ['daily', '每天定时'], ['manual', '仅手动'],
] as const
const lastSuccess = computed(() => {
  if (props.state.lastSuccessAt === null) return t('尚未完成同步')
  const date = new Date(props.state.lastSuccessAt * 1000)
  const today = new Date().toDateString() === date.toDateString()
  const formatted = today
    ? `${t('今天')} ${date.toLocaleTimeString(locale.value, { hour: '2-digit', minute: '2-digit' })}`
    : date.toLocaleString(locale.value, { year: 'numeric', month: 'numeric', day: 'numeric', hour: '2-digit', minute: '2-digit' })
  return t('上次读写：{date}', { date: formatted })
})
async function chooseFolder() {
  const previous = props.state.version
  await chooseUsageSyncFolder()
  if (props.state.version !== previous) reconcileScopeFilters()
}
function setTime(event: Event) {
  const field = event.target as HTMLInputElement
  if (field.validity.valid) void saveUsageSyncSchedule(props.state.schedule, field.value)
  else field.value = props.state.dailyTime
}
</script>

<template>
  <div class="sync-settings">
    <div class="setting-row">
      <label for="usage-sync">{{ t('iCloud 用量同步') }}</label>
      <Switch id="usage-sync" :model-value="state.enabled" @update:model-value="$event ? chooseFolder() : disableUsageSync()" />
    </div>
    <div v-if="state.enabled" class="dependent-settings">
      <div class="setting-row">
        <span>{{ t('同步文件夹') }}</span>
        <div class="sync-folder"><span :title="state.folderName ?? undefined">{{ state.folderName }}</span><Button variant="outline" size="sm" @click="chooseFolder">{{ t('更改…') }}</Button></div>
      </div>
      <div class="setting-row">
        <label for="sync-schedule">{{ t('同步计划') }}</label>
        <NativeSelect id="sync-schedule" :model-value="state.schedule" @change="saveUsageSyncSchedule(($event.target as HTMLSelectElement).value as UsageSyncSchedule, state.dailyTime)">
          <NativeSelectOption v-for="[value, label] in schedules" :key="value" :value="value">{{ t(label) }}</NativeSelectOption>
        </NativeSelect>
      </div>
      <div v-if="state.schedule === 'daily'" class="setting-row">
        <label for="sync-time">{{ t('同步时间') }}</label>
        <input id="sync-time" type="time" :value="state.dailyTime" required @change="setTime" />
      </div>
      <div class="setting-row">
        <div role="status" class="sync-status"><span>{{ lastSuccess }}</span><span v-if="state.status === 'waiting'">{{ t('等待 iCloud 下载') }}</span><span v-for="(message, index) in state.error?.split('\n')" :key="index">{{ backendText(message) }}</span></div>
        <Button variant="outline" size="sm" :disabled="state.status === 'syncing'" @click="syncUsageNow">{{ state.status === 'syncing' ? t('同步中…') : t('立即同步') }}</Button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.sync-settings { display: grid; gap: 8px; margin-top: 12px; border-top: 1px solid var(--border); padding-top: 12px; }
.sync-settings .setting-row { margin-top: 0; }
.sync-folder { display: flex; align-items: center; gap: 8px; min-width: 0; }
.sync-folder span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.sync-status { display: grid; gap: 2px; color: var(--muted); font-size: 12px; overflow-wrap: anywhere; }
</style>

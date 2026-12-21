<script setup lang="ts">
import { t } from '@/lib/i18n'
import { computed, watch } from 'vue'
import { useWindowFocus } from '@vueuse/core'
import { execute, manualUpdateCheck, notificationGuideOpen, openExternal, snapshot, updateResult } from '@/lib/app'
import { Button } from '@/components/ui/button'
import AppDialogContent from './AppDialogContent.vue'
import { Dialog, DialogHeader, DialogTitle, DialogDescription } from '@/components/ui/dialog'
import ReleaseNotes from './ReleaseNotes.vue'

const result = computed<typeof updateResult.value>(previous => updateResult.value ?? previous ?? null)
const windowFocused = useWindowFocus()
let dismissedVersion: string | null = null
watch(() => snapshot.value.update, update => {
  if (!['available', 'current', 'error'].includes(update.status)) return
  const manual = manualUpdateCheck.value
  manualUpdateCheck.value = false
  if (update.status === 'available' && (manual || update.version !== dismissedVersion)) {
    updateResult.value = { ...update }
  }
}, { immediate: true })
function dismiss() {
  if (updateResult.value) dismissedVersion = updateResult.value.version
  updateResult.value = null
}
</script>
<template>
  <Dialog :open="updateResult !== null && windowFocused && snapshot.installedReleaseNotes === null && !notificationGuideOpen" @update:open="value => { if (!value) dismiss() }">
    <AppDialogContent class="update-result-dialog" @pointer-down-outside.prevent>
      <DialogHeader>
        <DialogTitle>{{ t('发现新版本 {version}', { version: result?.version ?? '' }) }}</DialogTitle>
        <DialogDescription>{{ t('当前版本 {version}', { version: snapshot.version }) }}</DialogDescription>
      </DialogHeader>
      <div v-if="result?.notes" class="update-notes-content"><ReleaseNotes :notes="result.notes" /></div>
      <div class="dialog-actions">
        <Button variant="outline" @click="dismiss">{{ result?.canInstall ? t('稍后') : t('好') }}</Button>
        <Button v-if="result?.canInstall" @click="dismiss(); execute('install_update')">{{ t('更新并重启') }}</Button>
        <Button v-else-if="result?.version" variant="outline" @click="openExternal('https://github.com/sunpm/codex-quota/releases')">{{ t('查看发布页') }}</Button>
      </div>
    </AppDialogContent>
  </Dialog>
</template>

<style scoped>
.update-result-dialog { width: min(640px, calc(100vw - 48px)); max-width: none; }
.update-notes-content { max-height: min(480px, calc(100vh - 220px)); overflow: auto; }
</style>

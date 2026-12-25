<script setup lang="ts">
import { computed } from 'vue'
import { ArrowRight } from '@lucide/vue'
import { backendText, locale, t, updateDownloadLabel } from '@/lib/i18n'
import { execute, notificationGuideOpen, openExternal, snapshot, updateDialogOpen } from '@/lib/app'
import { Button } from '@/components/ui/button'
import AppDialogContent from './AppDialogContent.vue'
import { Dialog, DialogHeader, DialogTitle, DialogDescription } from '@/components/ui/dialog'
import ReleaseNotes from './ReleaseNotes.vue'

const update = computed(() => snapshot.value.update)
const megabytes = (bytes: number) => `${(bytes / 1_000_000).toFixed(1)} MB`
const title = computed(() => {
  switch (update.value.status) {
    case 'available': return t('发现新版本')
    case 'current': return t('已是最新版本')
    case 'downloading': return updateDownloadLabel(update.value)
    case 'installing': return t('正在安装…')
    case 'installError': return t('更新失败')
    case 'error': return t('检查失败')
    default: return t('正在检查…')
  }
})
const releases = 'https://github.com/sunpm/codex-quota/releases'
</script>

<template>
  <Dialog :open="updateDialogOpen && snapshot.installedReleaseNotes === null && !notificationGuideOpen" @update:open="updateDialogOpen = $event">
    <AppDialogContent class="tabular-nums" @pointer-down-outside.prevent>
      <DialogHeader>
        <DialogTitle aria-live="polite">{{ title }}</DialogTitle>
        <DialogDescription v-if="update.status === 'available'" class="flex items-center gap-2">
          v{{ snapshot.version }} <ArrowRight :size="14" /> <strong class="text-foreground">v{{ update.version }}</strong>
          <time v-if="update.publishedAt != null" class="ml-auto">{{ new Date(update.publishedAt * 1000).toLocaleDateString(locale, { dateStyle: 'medium' }) }}</time>
        </DialogDescription>
        <DialogDescription v-else>{{ t('当前版本 {version}', { version: snapshot.version }) }}</DialogDescription>
      </DialogHeader>
      <ReleaseNotes v-if="update.status === 'available'" :notes="update.notes" :version="update.canInstall ? update.version : null"
        @shown="execute('mark_release_notes_shown', { preview: true })">
        <Button variant="outline" @click="updateDialogOpen = false">{{ t('稍后') }}</Button>
        <Button v-if="update.canInstall" @click="execute('install_update')">{{ t('下载、安装并重启') }}</Button>
        <Button v-else @click="openExternal(releases)">{{ t('查看发布页') }}</Button>
      </ReleaseNotes>
      <progress v-if="update.status === 'downloading'" :aria-label="title"
        :value="update.totalBytes == null ? undefined : update.downloadedBytes" :max="update.totalBytes ?? undefined" />
      <p v-if="update.error" class="update-error">{{ backendText(update.error) }}</p>
      <div v-if="update.status !== 'installing' && update.status !== 'available'" class="dialog-actions">
        <span v-if="update.status === 'downloading'" class="mr-auto text-muted-foreground">
          {{ megabytes(update.downloadedBytes) }}<template v-if="update.totalBytes != null"> / {{ megabytes(update.totalBytes) }}</template>
        </span>
        <Button v-if="update.status === 'checking' || update.status === 'downloading'" variant="outline" @click="execute('cancel_update'); updateDialogOpen = false">
          {{ update.status === 'checking' ? t('取消检查') : t('取消下载') }}
        </Button>
        <template v-else-if="update.status === 'error' || update.status === 'installError'">
          <Button variant="outline" @click="openExternal(releases)">{{ t('手动下载') }}</Button>
          <Button @click="execute(update.status === 'error' ? 'check_update' : 'install_update')">{{ t('重试') }}</Button>
        </template>
        <Button v-else @click="updateDialogOpen = false">{{ t('好') }}</Button>
      </div>
    </AppDialogContent>
  </Dialog>
</template>

<style scoped>
.update-error { overflow-wrap: anywhere; color: var(--warning-text); }
progress { width: 100%; accent-color: var(--primary); }
</style>

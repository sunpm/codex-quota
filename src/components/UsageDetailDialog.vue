<script setup lang="ts">
import { locale, t } from '@/lib/i18n'
import { computed, ref, watch } from 'vue'
import { refAutoReset } from '@vueuse/core'
import { isDesktop } from '@/lib/app'
import { cachedUsage, useUsageQuery, type RecordOrder, type UnpricedModel, type UsageFilter, type UsagePage } from '@/lib/usage-query'
import { privateSession } from '@/lib/privacy'
import { invoke } from '@tauri-apps/api/core'
import { Check, Copy, ExternalLink } from '@lucide/vue'
import type { AppSnapshot, UsageRecord } from '@/types'
import { billingTier, costLabel, costTooltip, shortTokens, summarize, summaryMoney } from '@/lib/usage'
import UsageRecordTable from './UsageRecordTable.vue'
import SessionAnalysis from './SessionAnalysis.vue'
import { Button } from '@/components/ui/button'
import AppDialogContent from './AppDialogContent.vue'
import { Dialog, DialogHeader, DialogTitle, DialogDescription } from '@/components/ui/dialog'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'

const props = defineProps<{ title: string; filter: UsageFilter; groupKey: string; kind: string; reason?: UnpricedModel['reason']; records: UsageRecord[]; state: AppSnapshot; sessionScope?: UsageRecord[] }>()
const open = ref(true)
const emit = defineEmits<{ close: [] }>()
const order = ref<RecordOrder>()
const paged = computed(() => isDesktop && !props.sessionScope)
const page = useUsageQuery(() => paged.value && order.value ? cachedUsage<UsagePage>('get_usage_page', {
  query: { filter: { ...props.filter, search: '' }, group: 'record', scope: { kind: props.kind, key: props.groupKey, reason: props.reason }, ...order.value },
}, 'dialog') : null)
const tableState = computed(() => page.value ? { ...props.state, usage: { ...props.state.usage, ...page.value.metadata } } : props.state)
const total = computed(() => page.value?.total ?? summarize(props.records))
const threadView = computed(() => {
  const root = props.records[0]?.session
  if (!root || !props.sessionScope || props.records[0].service !== 'codex') return null
  const children = new Map<string, string[]>()
  for (const [child, parent] of Object.entries(props.state.usage.codexThreadParents)) {
    const siblings = children.get(parent)
    if (siblings) siblings.push(child)
    else children.set(parent, [child])
  }
  if (!children.has(root)) return null

  const threads = new Map<string, { id: string; depth: number; records: UsageRecord[] }>()
  function visit(id: string, depth: number) {
    if (threads.has(id)) return
    threads.set(id, { id, depth, records: [] })
    for (const child of children.get(id) ?? []) visit(child, depth + 1)
  }
  visit(root, 0)
  for (const record of props.sessionScope) {
    if (record.service === 'codex' && record.session !== root) threads.get(record.session)?.records.push(record)
  }
  const options = [...threads.values()].filter(thread => thread.records.length > 0)
  const descendants = options.flatMap(thread => thread.records)
  return {
    root, options,
    summaries: [
      { label: t('含子代理'), total: summarize([...props.records, ...descendants]) },
      { label: t('本对话'), total: total.value },
      { label: t('子代理'), total: summarize(descendants) },
    ],
  }
})
const selectedThread = ref('')
const activeThread = computed(() => threadView.value?.options.find(thread => thread.id === selectedThread.value))
const visibleRecords = computed<UsageRecord[]>((previous) => {
  const records = page.value?.records ?? activeThread.value?.records ?? props.records
  // The live date range changes on clock ticks even when the selected records stay the same.
  return previous?.length === records.length && records.every((record, i) => record === previous[i]) ? previous : records
})
const sessions = computed(() => page.value?.context?.sessions ?? [...new Set(visibleRecords.value.map(record => record.session))])
const actionSession = computed(() => {
  if (props.state.settings.privacyMode) return null
  const record = props.sessionScope && visibleRecords.value[0]
  return record && /^[\da-f]{8}-(?:[\da-f]{4}-){3}[\da-f]{12}$/i.test(record.session) ? record.session : null
})
const actionFailure = ref<'open' | 'copy' | null>(null)
const copied = refAutoReset(false, 1500)
watch(actionSession, () => { actionFailure.value = null; copied.value = false })
const canOpen = computed(() => !actionFailure.value && !copied.value && actionSession.value !== null
  && visibleRecords.value[0].service === 'codex' && props.state.usage.localCodexThreads.includes(actionSession.value))
const actionLabel = computed(() => t(canOpen.value ? '在 Codex 中打开' : copied.value ? '已复制会话 ID' : '复制会话 ID'))
async function handleSessionAction() {
  const threadId = actionSession.value
  if (!threadId) return
  if (canOpen.value) {
    await invoke('open_codex_thread', { threadId }).catch(() => { actionFailure.value = 'open' })
    return
  }
  if (!navigator.clipboard) { actionFailure.value = 'copy'; return }
  await navigator.clipboard.writeText(threadId).then(() => {
    copied.value = true
    actionFailure.value = null
  }, () => { actionFailure.value = 'copy' })
}
const directories = computed(() => {
  const paths = page.value?.context?.directories ?? [...new Set(visibleRecords.value.map(record => record.project))].filter(Boolean).sort()
  return paths.map(directory => ({ directory, root: tableState.value.usage.projectRoots[directory] ?? directory }))
})
const tiers = computed(() => {
  const order = ['Standard', 'Fast', 'Ultrafast', 'unknown']
  const totals = page.value?.context?.tiers
  if (totals) return order.filter(tier => totals[tier]).map(tier => ({ tier, total: totals[tier] }))
  const groups = new Map<string, UsageRecord[]>()
  for (const record of visibleRecords.value) {
    const tier = billingTier(record), items = groups.get(tier) ?? []
    items.push(record); groups.set(tier, items)
  }
  return order.filter(tier => groups.has(tier)).map(tier => ({ tier, total: summarize(groups.get(tier)!) }))
})
</script>
<template>
  <Dialog v-model:open="open">
    <AppDialogContent class="detail-dialog" @close-auto-focus="emit('close')" :class="{ 'session-dialog': sessionScope }">
      <DialogHeader :class="{ 'session-header': sessionScope }">
        <div class="detail-title">
          <DialogTitle :title="title">{{ title }}</DialogTitle>
          <Button v-if="actionSession" variant="ghost" size="icon-xs" :title="actionLabel" :aria-label="actionLabel" @click="handleSessionAction">
            <ExternalLink v-if="canOpen" /><Check v-else-if="copied" /><Copy v-else />
          </Button>
        </div>
        <div class="detail-caption">
          <DialogDescription>{{ t('{count} 条用量记录 · 当前筛选范围', { count: (page?.total.count ?? visibleRecords.length).toLocaleString(locale) }) }}</DialogDescription>
          <div v-if="threadView?.options.length" class="thread-filter">
            <label for="detail-thread">{{ t('对话') }}</label>
            <NativeSelect id="detail-thread" :model-value="activeThread?.id ?? threadView.root" @change="selectedThread = ($event.target as HTMLSelectElement).value">
              <NativeSelectOption :value="threadView.root">{{ t('本对话') }}</NativeSelectOption>
              <NativeSelectOption v-for="thread in threadView.options" :key="thread.id" :value="thread.id">{{ '　'.repeat(thread.depth - 1) }}{{ state.settings.privacyMode ? privateSession('codex', thread.id) : state.usage.sessionTitles[thread.id] || thread.id }}</NativeSelectOption>
            </NativeSelect>
          </div>
        </div>
      </DialogHeader>
      <div v-if="actionFailure" class="notice warning" role="alert">{{ t(actionFailure === 'open' ? '无法打开 Codex，可复制会话 ID。' : '复制失败，请手动复制会话 ID。') }}</div>
      <div :class="sessionScope ? 'session-body' : 'contents'">
        <SessionAnalysis v-if="sessionScope" :key="visibleRecords[0].session" :records="visibleRecords" :state="state" />
        <div class="detail-context">
          <dl v-if="threadView" class="thread-summary">
            <div v-for="item in threadView.summaries" :key="item.label">
              <dt>{{ item.label }}</dt>
              <dd><strong>{{ item.total.tokens.toLocaleString(locale) }} Tokens</strong></dd>
              <dd :title="costTooltip(item.total)">{{ costLabel(item.total) }} <span :class="{ 'unpriced-text': item.total.count && !item.total.priced }">{{ summaryMoney(item.total) }}</span></dd>
              <dd v-if="item.total.unpriced" class="muted">{{ t('已计价 {priced}/{count} 条', { priced: item.total.priced, count: item.total.count }) }}</dd>
            </div>
          </dl>
          <div v-else-if="!sessionScope" class="detail-totals"><strong>{{ total.tokens.toLocaleString(locale) }} Tokens</strong><span>{{ costLabel(total) }} <strong :class="{ 'unpriced-text': total.count && !total.priced }" :title="costTooltip(total)">{{ summaryMoney(total) }}</strong><span class="muted"> · {{ t('API 等价估算') }}</span></span></div>
          <template v-if="!state.settings.privacyMode">
            <div v-if="sessions.length === 1" class="session-identity"><span class="muted">{{ t('会话 ID') }}</span><code>{{ sessions[0] }}</code></div>
            <details v-else><summary>{{ t('会话 ID（{count}）', { count: sessions.length.toLocaleString(locale) }) }}</summary><code v-for="session in sessions" :key="session" class="session-id">{{ session }}</code></details>
            <details v-if="directories.length"><summary>{{ t('工作目录') }}</summary><div v-for="{ directory, root } in directories" :key="directory" class="directory"><code>{{ directory }}</code><div v-if="root !== directory" class="muted">{{ t('主项目：') }}<code>{{ root }}</code></div></div></details>
          </template>
          <div v-if="tiers.length > 1" class="tier-summary"><div v-for="item in tiers" :key="item.tier"><h3>{{ item.tier === 'unknown' ? t('未知档位') : item.tier }}</h3><span :title="item.total.tokens.toLocaleString(locale)">{{ shortTokens(item.total.tokens) }} Tokens</span><span class="muted" :title="costTooltip(item.total)">{{ costLabel(item.total) }} {{ summaryMoney(item.total) }}</span></div></div>
        </div>
        <UsageRecordTable :records="visibleRecords" :state="tableState" :remote-total="paged ? total.count : undefined" @order="order = $event" :reset-key="activeThread?.id" />
      </div>
      <div class="dialog-actions"><Button @click="open = false">{{ t('完成') }}</Button></div>
    </AppDialogContent>
  </Dialog>
</template>
<style scoped>
.detail-context { display: grid; gap: 12px; font-size: 12px; max-height: 32vh; overflow: auto; flex-shrink: 0; }
.session-header { flex-flow: row wrap; align-items: center; justify-content: space-between; padding-right: 32px; }
.session-header .detail-title { display: flex; align-items: center; min-width: 0; max-width: 100%; gap: 4px; }
.session-header :deep([data-slot=dialog-title]) { min-width: 0; padding-right: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.detail-caption { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; }
.session-body { min-height: 0; overflow: auto; display: flex; flex-direction: column; gap: 12px; padding-right: 4px; }
.session-body .detail-context { overflow: visible; max-height: none; }
.session-body :deep(.record-table-content) { flex: none; }
.session-body :deep(.detail-toolbar) { padding-inline: 0; }
.session-body :deep(.table-scroll) { max-height: 310px; }
.thread-summary { display: flex; flex-wrap: wrap; gap: 12px 28px; font-variant-numeric: tabular-nums; }
.thread-summary > div { display: grid; align-content: start; gap: 2px; }
.thread-summary dt { color: var(--muted); }
.thread-summary strong { font-size: 14px; }
.thread-filter { display: flex; align-items: center; gap: 8px; min-width: 0; }
.thread-filter :deep([data-slot=native-select-wrapper]) { min-width: 0; max-width: min(55vw, 32rem); }
.detail-totals, .session-identity { display: flex; flex-wrap: wrap; align-items: baseline; gap: 8px 16px; font-variant-numeric: tabular-nums; }
.detail-context code { user-select: text; overflow-wrap: anywhere; }
.detail-context summary { cursor: pointer; width: fit-content; }
.session-id { display: block; margin-top: 6px; }
.directory { display: grid; gap: 4px; margin-top: 8px; }
.tier-summary { display: flex; flex-wrap: wrap; gap: 12px 28px; padding-top: 12px; border-top: 1px solid var(--border); font-variant-numeric: tabular-nums; }
.tier-summary > div { display: grid; gap: 4px; }
</style>

<script setup lang="ts">
import { privateProject, privateSession } from '@/lib/privacy'
import { locale, t } from '@/lib/i18n'
import { computed, ref, watch } from 'vue'
import { useLocalStorage } from '@vueuse/core'
import { isPlainObject } from '@pmun/utils'
import { ChevronRight } from '@lucide/vue'
import type { RecordOrder } from '@/lib/usage-query'
import type { AppSnapshot, UsageRecord } from '@/types'
import { basename, billingTierLabel, costLabel, dateText, exactMoney, modelName, money, outputSpeed, reportedTokenCount, serviceName, shortTokens } from '@/lib/usage'
import { compareTableNumbers, useTablePagination, type SortDirection } from '@/lib/table'
import DetailColumnsMenu from './DetailColumnsMenu.vue'
import TablePagination from './TablePagination.vue'
import TableSortButton from './TableSortButton.vue'
import UsageRecordDialog from './UsageRecordDialog.vue'

const props = defineProps<{ records: UsageRecord[]; state: AppSnapshot; showIdentity?: boolean; resetKey?: string; remoteTotal?: number }>()
const emit = defineEmits<{ order: [value: RecordOrder] }>()
const selectedId = ref<string | null>(null)
const selected = computed(() => selectedId.value ? props.records.find(record => record.id === selectedId.value) : undefined)
let recordButton: HTMLButtonElement | null = null
function openRecord(record: UsageRecord, event: MouseEvent) {
  recordButton = (event.currentTarget as HTMLTableRowElement).querySelector('.record-link')
  selectedId.value = record.id
}
interface Column {
  id: string; label: string; width: number; min: number; numeric?: boolean; optional?: boolean
  value: (record: UsageRecord) => string; title?: (record: UsageRecord) => string
  sortValue?: (record: UsageRecord) => number | null
}
const timeFormat = computed(() => new Intl.DateTimeFormat(locale.value, {
  month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit', hourCycle: 'h23',
}))
const allColumns = computed<Column[]>(() => [
  { id: 'time', label: t('时间'), width: 120, min: 100, sortValue: r => r.date, value: (r: UsageRecord) => timeFormat.value.format(r.date * 1000).replace(', ', ' '), title: (r: UsageRecord) => dateText(r.date, true) },
  { id: 'model', label: t('模型'), width: 140, min: 100, value: (r: UsageRecord) => modelName(r.model) },
  { id: 'cost', label: locale.value === 'en' ? 'Est. cost' : costLabel(), width: 105, min: 100, numeric: true, sortValue: r => r.cost === null ? null : Number(r.cost), value: (r: UsageRecord) => money(r.cost), title: (r: UsageRecord) => exactMoney(r.cost) },
  ...(props.showIdentity ? props.state.settings.privacyMode ? [
    { id: 'session', label: t('对话'), width: 168, min: 120, value: (r: UsageRecord) => privateSession(r.service, r.session) },
    { id: 'project', label: t('项目'), width: 116, min: 100, value: (r: UsageRecord) => privateProject(r, props.state.usage.projectRoots) },
  ] : [
    { id: 'session', label: t('对话'), width: 168, min: 120, value: (r: UsageRecord) => (r.service === 'codex' ? props.state.usage.sessionTitles[r.session] : undefined) || `${basename(props.state.usage.projectRoots[r.project] ?? r.project)} · ${r.session.slice(0, 12)}`, title: (r: UsageRecord) => `${(r.service === 'codex' ? props.state.usage.sessionTitles[r.session] : undefined) || r.session}\n${r.session}` },
    { id: 'project', label: t('项目'), width: 116, min: 100, value: (r: UsageRecord) => basename(props.state.usage.projectRoots[r.project] ?? r.project), title: (r: UsageRecord) => r.project },
  ] : []),
  { id: 'input', label: t('新增输入'), width: 90, min: 75, numeric: true, sortValue: r => reportedTokenCount(r, 'input'), value: (r: UsageRecord) => r.tokens.inputReported === false ? '—' : shortTokens(r.tokens.input), title: (r: UsageRecord) => r.tokens.inputReported === false ? t('来源未报告') : r.tokens.input.toLocaleString(locale.value) },
  { id: 'output', label: t('输出'), width: 80, min: 64, numeric: true, sortValue: r => reportedTokenCount(r, 'output'), value: (r: UsageRecord) => r.tokens.outputReported === false ? '—' : shortTokens(r.tokens.output), title: (r: UsageRecord) => r.tokens.outputReported === false ? t('来源未报告') : r.tokens.output.toLocaleString(locale.value) },
  { id: 'cached', label: t('缓存命中'), width: 90, min: 75, numeric: true, sortValue: r => reportedTokenCount(r, 'cached'), value: (r: UsageRecord) => r.tokens.cachedReported === false ? '—' : shortTokens(r.tokens.cached), title: (r: UsageRecord) => r.tokens.cachedReported === false ? t('来源未报告') : r.tokens.cached.toLocaleString(locale.value) },
  { id: 'cacheWrite', label: t('缓存写入'), width: 90, min: 75, numeric: true, optional: true, sortValue: r => (r.tokens.cacheWriteReported || r.tokens.cacheWrite > 0) ? r.tokens.cacheWrite : null, value: (r: UsageRecord) => (r.tokens.cacheWriteReported || r.tokens.cacheWrite > 0) ? shortTokens(r.tokens.cacheWrite) : '—', title: (r: UsageRecord) => (r.tokens.cacheWriteReported || r.tokens.cacheWrite > 0) ? r.tokens.cacheWrite.toLocaleString(locale.value) : t('日志未报告') },
  { id: 'service', label: t('服务'), width: 96, min: 90, value: (r: UsageRecord) => serviceName(r.service) },
  { id: 'speed', label: t('速度'), width: 100, min: 85, numeric: true, optional: true, sortValue: outputSpeed, value: r => {
    const speed = outputSpeed(r)
    return speed === null ? '—' : `≈${speed.toFixed(1)} t/s`
  } },
  { id: 'firstToken', label: t('首字'), width: 80, min: 64, numeric: true, optional: true, sortValue: r => r.estimatedFirstToken ?? null, value: (r: UsageRecord) => r.estimatedFirstToken != null ? `≈${r.estimatedFirstToken.toFixed(2)}s` : '—' },
  { id: 'billingTier', label: t('计费档位'), width: 150, min: 100, optional: true, value: (r: UsageRecord) => r.service === 'antigravity' ? '—' : billingTierLabel(r) },
])
const columns = computed(() => allColumns.value.filter(column => !column.optional || props.state.settings.detailColumns.includes(column.id)))
const widths = useLocalStorage<Record<string, number>>('usage.detail.widths.v1', {}, {
  serializer: {
    read(raw) {
      const saved: unknown = JSON.parse(raw)
      if (!isPlainObject(saved)) return {}
      return Object.fromEntries(allColumns.value.flatMap(column => {
        const width = saved[column.id]
        return typeof width === 'number' && Number.isFinite(width) ? [[column.id, Math.min(800, Math.max(column.min, width))]] : []
      }))
    },
    write: JSON.stringify,
  },
})
const sort = ref('time')
const direction = ref<SortDirection>('desc')
const sortedRecords = computed(() => {
  if (props.remoteTotal !== undefined) return props.records
  const column = allColumns.value.find(column => column.id === sort.value)!
  return [...props.records].sort((a, b) => compareTableNumbers(column.sortValue!(a), column.sortValue!(b), direction.value) || a.id.localeCompare(b.id))
})
const { page, pageSize, pageRows } = useTablePagination(sortedRecords, 'usage.detail.pageSize.v1', () => props.remoteTotal)
watch([page, pageSize, sort, direction], () => {
  if (props.remoteTotal !== undefined) emit('order', { page: page.value, pageSize: pageSize.value, sort: sort.value, descending: direction.value === 'desc' })
}, { immediate: true })
const tableScroll = ref<HTMLElement | null>(null)
watch([sort, direction, () => props.resetKey], () => { page.value = 1 }, { flush: 'sync' })
watch([page, pageSize, sort, direction, () => props.resetKey], () => { tableScroll.value?.scrollTo(0, 0) }, { flush: 'post' })
watch(columns, visible => { if (!visible.some(column => column.id === sort.value)) { sort.value = 'time'; direction.value = 'desc' } })
function selectSort(column: Column) {
  direction.value = sort.value === column.id && direction.value === 'desc' ? 'asc' : 'desc'
  sort.value = column.id
}
const tableWidth = computed(() => columns.value.reduce((sum, column) => sum + (widths.value[column.id] ?? column.width), 0))
function freezeColumnWidths(row: HTMLElement) {
  Array.from(row.children).forEach((cell, index) => { widths.value[columns.value[index]!.id] = cell.getBoundingClientRect().width })
}
function resizeColumn(event: PointerEvent, column: Column) {
  if (event.button !== 0) return
  const handle = event.currentTarget as HTMLElement
  freezeColumnWidths(handle.parentElement!.parentElement!)
  const start = event.clientX, width = widths.value[column.id]!
  handle.setPointerCapture(event.pointerId)
  const move = (next: PointerEvent) => { widths.value[column.id] = Math.min(800, Math.max(column.min, width + next.clientX - start)) }
  const stop = () => { handle.removeEventListener('pointermove', move); handle.removeEventListener('lostpointercapture', stop) }
  handle.addEventListener('pointermove', move); handle.addEventListener('lostpointercapture', stop)
}
function stepColumn(event: KeyboardEvent, column: Column, amount: number) {
  freezeColumnWidths((event.currentTarget as HTMLElement).parentElement!.parentElement!)
  widths.value[column.id] = Math.min(800, Math.max(column.min, widths.value[column.id]! + amount))
}
</script>
<template>
  <div class="record-table-content">
    <div v-if="!showIdentity" class="detail-toolbar"><slot name="toolbar" /><div class="heading-actions"><span class="muted">{{ t('可选列') }}</span><DetailColumnsMenu :selected="state.settings.detailColumns" /></div></div>
    <div ref="tableScroll" class="table-scroll">
      <table class="detail-table" :style="{ width: `${tableWidth}px`, minWidth: widths.model === undefined ? '100%' : undefined }">
        <colgroup>
          <col v-for="column in columns" :key="column.id" :style="{ width: column.id === 'model' && widths.model === undefined ? undefined : `${widths[column.id] ?? column.width}px` }" />
        </colgroup>
        <thead><tr>
          <th v-for="column in columns" :key="column.id" :class="{ number: column.numeric }" :aria-sort="column.sortValue ? sort === column.id ? direction === 'asc' ? 'ascending' : 'descending' : 'none' : undefined">
            <TableSortButton v-if="column.sortValue" :label="column.label" :active="sort === column.id" :direction @click="selectSort(column)" />
            <template v-else>{{ column.label }}</template>
            <span class="column-resize" role="separator" tabindex="0" aria-orientation="vertical" :aria-label="t('调整{column}列宽', { column: column.label })"
              :aria-valuenow="Math.round(widths[column.id] ?? column.width)" :aria-valuemin="column.min" :aria-valuemax="800"
              @pointerdown.prevent="resizeColumn($event, column)" @keydown.left.prevent="stepColumn($event, column, -10)" @keydown.right.prevent="stepColumn($event, column, 10)" />
          </th>
        </tr></thead>
        <tbody>
          <tr v-for="record in pageRows" :key="record.id" :class="{ chosen: selectedId === record.id }" @click="openRecord(record, $event)">
            <td v-for="column in columns" :key="column.id" :class="{ number: column.numeric, 'model-cell': column.id === 'model', 'unpriced-text': column.id === 'cost' && record.cost === null }" :title="column.title ? column.title(record) : column.value(record)">
              <button v-if="column.id === 'time'" class="record-link" :aria-label="t('查看 {time} 的用量记录', { time: dateText(record.date, true) })">{{ column.value(record) }}<ChevronRight :size="12" /></button>
              <template v-else>{{ column.value(record) }}</template>
            </td>
          </tr>
        </tbody>
      </table>
      <div v-if="!records.length" class="empty-state">{{ state.usage.scannedAt === null ? t('尚未读取本机日志') : t('没有匹配的记录') }}</div>
    </div>
    <TablePagination v-model:page="page" v-model:page-size="pageSize" :total="remoteTotal ?? records.length" />
    <UsageRecordDialog v-if="selected" :record="selected" :state="state" @close="selectedId = null" @restore-focus="(recordButton?.isConnected ? recordButton : tableScroll?.querySelector<HTMLButtonElement>('.record-link'))?.focus()" />
  </div>
</template>
<style scoped>
.record-table-content { display: flex; flex-direction: column; min-height: 0; flex: 1; }
.detail-toolbar { display: flex; align-items: center; gap: 12px; padding: 10px 13px; flex-shrink: 0; font-size: 12px; }
.table-scroll { flex: 1; }
.record-link { display: inline-flex; align-items: center; max-width: 100%; gap: 4px; border-radius: 3px; color: var(--primary); }
.record-link:hover { text-decoration: underline; }
.detail-table { table-layout: fixed; font-variant-numeric: tabular-nums; }
.detail-table tbody tr { cursor: pointer; }
.detail-table td { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.table-page .detail-table { border-collapse: separate; border-spacing: 0; }
.table-page .detail-table :is(th, td):first-child { position: sticky; left: 0; border-right: 1px solid var(--border); }
.table-page .detail-table th:first-child { z-index: 3; }
.table-page .detail-table td:first-child { background: var(--card); z-index: 1; }
.table-page .detail-table tr:is(:hover, :focus-within, .chosen) td:first-child { background: var(--accent); }
.table-page .detail-table .record-link { color: var(--foreground); font-weight: 500; }
.record-link svg { min-width: 0; }
.table-page .detail-table .record-link svg { color: var(--muted); }
.table-page .detail-table td { padding-inline: 10px; }
.table-page .detail-table td:first-child { padding-right: 6px; }
.table-page .column-resize::after { content: ''; position: absolute; right: 2px; inset-block: 10px; width: 1px; background: var(--input); }
.column-resize { position: absolute; top: 0; bottom: 0; right: 0; width: 6px; cursor: col-resize; touch-action: none; }
.column-resize:hover, .column-resize:focus-visible { background: var(--primary); }
</style>

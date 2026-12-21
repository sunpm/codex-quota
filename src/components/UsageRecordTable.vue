<script setup lang="ts">
import { recordHitRate } from '@/lib/usage-performance'
import { privateProject, privateSession } from '@/lib/privacy'
import { locale, t } from '@/lib/i18n'
import { computed, ref, watch, watchPostEffect } from 'vue'
import { useLocalStorage } from '@vueuse/core'
import { isPlainObject } from '@pmun/utils'
import { ChevronRight } from '@lucide/vue'
import { detailColumnLabels, detailColumnOrder, isIdentityColumn, type DetailColumnId } from '@/lib/detail-columns'
import type { RecordOrder } from '@/lib/usage-query'
import type { AppSnapshot, SessionTokenKind, UsageRecord } from '@/types'
import { percent, basename, billingTierLabel, dateText, exactMoney, knownTokens, modelName, money, reportedTokenCount, serviceName, shortTokens, tokenCount } from '@/lib/usage'
import { compareTableNumbers, useTablePagination, type SortDirection } from '@/lib/table'
import DetailColumnsMenu from './DetailColumnsMenu.vue'
import TablePagination from './TablePagination.vue'
import TableHeaderHelp from './TableHeaderHelp.vue'
import TableSortButton from './TableSortButton.vue'
import UsageRecordDialog from './UsageRecordDialog.vue'

const props = defineProps<{ records: UsageRecord[]; state: AppSnapshot; showIdentity?: boolean; resetKey?: string; remoteTotal?: number; highlight?: string | null; afterFirst?: boolean | null }>()
const emit = defineEmits<{ order: [value: RecordOrder] }>()
const selectedId = ref<string | null>(null)
const selected = computed(() => selectedId.value ? props.records.find(record => record.id === selectedId.value) : undefined)
let recordButton: HTMLButtonElement | null = null
function openRecord(record: UsageRecord, event: MouseEvent) {
  recordButton = (event.currentTarget as HTMLTableRowElement).querySelector('.record-link')
  selectedId.value = record.id
}
interface ColumnData {
  width: number; min: number; numeric?: boolean
  value: (record: UsageRecord) => string; title?: (record: UsageRecord) => string
  sortValue?: (record: UsageRecord) => number | null
}
interface Column extends ColumnData {
  id: 'time' | DetailColumnId; label: string
}
function tokenColumn(kind: SessionTokenKind): ColumnData {
  const count = (record: UsageRecord) => reportedTokenCount(record, kind)
  return {
    width: kind === 'output' ? 80 : 90, min: kind === 'output' ? 64 : 75, numeric: true, sortValue: count,
    value: r => count(r) === null ? '—' : shortTokens(r.tokens[kind]),
    title: r => count(r)?.toLocaleString(locale.value) ?? t(kind === 'cacheWrite' ? '日志未报告' : '来源未报告'),
  }
}
const timeFormat = computed(() => new Intl.DateTimeFormat(locale.value, {
  month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit', hourCycle: 'h23',
}))
const allColumns = computed<Column[]>(() => {
  const { privacyMode } = props.state.settings
  const { sessionTitles, projectRoots } = props.state.usage
  const firstTokenWidth = locale.value === 'en' ? 124 : 88
  const definitions: Record<DetailColumnId, ColumnData> = {
    model: {
      width: 140, min: 100, value: r => modelName(r.model),
      title: r => r.reasoningEffort ? `${modelName(r.model)}\n${t('思考强度')} · ${r.reasoningEffort}` : modelName(r.model),
    },
    tokens: {
      width: 94, min: 78, numeric: true, sortValue: tokenCount, value: r => shortTokens(tokenCount(r)),
      title: r => `${knownTokens(r) ? t('总 Tokens') : t('已知用量')} · ${tokenCount(r).toLocaleString(locale.value)}`,
    },
    cost: { width: 105, min: 100, numeric: true, sortValue: r => r.cost === null ? null : Number(r.cost), value: r => money(r.cost), title: r => exactMoney(r.cost) },
    input: tokenColumn('input'),
    output: tokenColumn('output'),
    cached: tokenColumn('cached'),
    cacheWrite: tokenColumn('cacheWrite'),
    speed: {
      width: 100, min: locale.value === 'en' ? 100 : 88, numeric: true, sortValue: r => r.speed,
      value: r => r.speed === null ? '—' : `≈${r.speed.toFixed(1)} t/s`,
    },
    hitRate: { width: 122, min: 110, numeric: true, sortValue: recordHitRate, value: r => percent(recordHitRate(r)) },
    firstToken: { width: firstTokenWidth, min: firstTokenWidth, numeric: true, sortValue: r => r.estimatedFirstToken ?? null, value: r => r.estimatedFirstToken != null ? `≈${r.estimatedFirstToken.toFixed(2)}s` : '—' },
    session: {
      width: 168, min: 120,
      value: privacyMode ? r => privateSession(r.service, r.session)
        : r => (r.service === 'codex' ? sessionTitles[r.session] : undefined) || `${basename(projectRoots[r.project] ?? r.project)} · ${r.session.slice(0, 12)}`,
      title: privacyMode ? undefined : r => `${(r.service === 'codex' ? sessionTitles[r.session] : undefined) || r.session}\n${r.session}`,
    },
    project: {
      width: 116, min: 100,
      value: privacyMode ? r => privateProject(r, projectRoots) : r => basename(projectRoots[r.project] ?? r.project),
      title: privacyMode ? undefined : r => r.project,
    },
    service: { width: 96, min: 90, value: r => serviceName(r.service) },
    billingTier: { width: 150, min: 100, value: r => r.service === 'antigravity' ? '—' : billingTierLabel(r) },
  }
  return [
    { id: 'time', label: t('时间'), width: 120, min: 100, sortValue: r => r.date, value: r => timeFormat.value.format(r.date * 1000).replace(', ', ' '), title: r => dateText(r.date, true) },
    ...detailColumnOrder.value.map(id => ({
      id, ...definitions[id],
      label: id === 'tokens' ? 'Tokens' : id === 'cost' && locale.value === 'en' ? 'Est. cost' : t(detailColumnLabels[id]),
    })),
  ]
})
const columns = computed(() => allColumns.value.filter(({ id }) =>
  id === 'time' || (props.state.settings.detailColumns.includes(id) && (props.showIdentity || !isIdentityColumn(id))),
))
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
const sort = ref(props.highlight === 'firstToken' && columns.value.some(c => c.id === 'firstToken') ? 'firstToken' : 'time')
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
watch([page, pageSize, sort, direction, () => props.resetKey], () => {
  tableScroll.value?.scrollTo(props.highlight ? tableScroll.value.scrollLeft : 0, 0)
}, { flush: 'post' })
const hasRecords = computed(() => !!props.records.length)
watchPostEffect(() => {
  const index = columns.value.findIndex(column => column.id === props.highlight)
  if (index < 0 || !hasRecords.value) return
  tableScroll.value?.querySelectorAll('th')[index]?.scrollIntoView({ inline: 'nearest', block: 'nearest' })
})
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
    <div v-if="!showIdentity" class="detail-toolbar"><slot name="toolbar" /><div class="heading-actions"><DetailColumnsMenu :selected="state.settings.detailColumns" nested /></div></div>
    <div ref="tableScroll" class="table-scroll">
      <table class="detail-table" :style="{ width: `${tableWidth}px`, minWidth: widths.time === undefined ? '100%' : undefined }">
        <colgroup>
          <col v-for="column in columns" :key="column.id" :style="{ width: column.id === 'model' && widths.model === undefined ? undefined : `${widths[column.id] ?? column.width}px` }" />
        </colgroup>
        <thead><tr>
          <th v-for="column in columns" :key="column.id" :class="{ number: column.numeric }" :aria-sort="column.sortValue ? sort === column.id ? direction === 'asc' ? 'ascending' : 'descending' : 'none' : undefined">
            <TableHeaderHelp v-if="column.id === 'speed' || column.id === 'firstToken' || column.id === 'hitRate'" :metric="column.id" :after-first="showIdentity ? afterFirst : null">
              <TableSortButton title="" :label="column.label" :active="sort === column.id" :direction @click="selectSort(column)" />
            </TableHeaderHelp>
            <TableSortButton v-else-if="column.sortValue" :label="column.label" :active="sort === column.id" :direction @click="selectSort(column)" />
            <template v-else>{{ column.label }}</template>
            <span class="column-resize" role="separator" tabindex="0" aria-orientation="vertical" :aria-label="t('调整{column}列宽', { column: column.label })"
              :aria-valuenow="Math.round(widths[column.id] ?? column.width)" :aria-valuemin="column.min" :aria-valuemax="800"
              @pointerdown.prevent="resizeColumn($event, column)" @keydown.left.prevent="stepColumn($event, column, -10)" @keydown.right.prevent="stepColumn($event, column, 10)" />
          </th>
        </tr></thead>
        <tbody>
          <tr v-for="record in pageRows" :key="record.id" :class="{ chosen: selectedId === record.id }" @click="openRecord(record, $event)">
            <td v-for="column in columns" :key="column.id" :class="{ number: column.numeric, 'filter-match': column.id === highlight, 'model-cell': column.id === 'model', 'unpriced-text': column.id === 'cost' && record.cost === null }" :title="column.title ? column.title(record) : column.value(record)">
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
.filter-match { color: var(--quota-warning); font-weight: 600; }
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

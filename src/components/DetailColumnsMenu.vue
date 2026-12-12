<script setup lang="ts">
import { locale, t } from '@/lib/i18n'
import { computed, nextTick } from 'vue'
import { UseSortable } from '@vueuse/integrations/useSortable/component'
import { ChevronDown, Columns3, GripVertical, RotateCcw } from '@lucide/vue'
import { changeSettings } from '@/lib/app'
import { defaultColumnOrder, defaultDetailColumns, detailColumnLabels, detailColumnOrder, isIdentityColumn, type DetailColumnId } from '@/lib/detail-columns'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'

const props = defineProps<{ selected: DetailColumnId[]; summary?: boolean; nested?: boolean }>()
const available = (id: DetailColumnId) => !props.nested || !isIdentityColumn(id)
const columns = computed({
  get: () => detailColumnOrder.value.filter(available),
  set(order: DetailColumnId[]) {
    // 详情弹窗没有对话和项目列，调序时保留它们在明细页的位置。
    let index = 0
    detailColumnOrder.value = detailColumnOrder.value.map(id => available(id) ? order[index++] : id)
  },
})
const label = computed(() => columns.value.filter(id => props.selected.includes(id))
  .map(id => t(detailColumnLabels[id])).join(locale.value === 'en' ? ', ' : '、') || t('不显示'))
const customized = computed(() => {
  const defaults = defaultColumnOrder.filter(available)
  return columns.value.some((id, index) => id !== defaults[index] || props.selected.includes(id) !== defaultDetailColumns.includes(id))
})
function select(id: DetailColumnId, checked: boolean | 'indeterminate') {
  void changeSettings({ detailColumns: checked === true ? [...props.selected, id] : props.selected.filter(item => item !== id) })
}
function move(event: KeyboardEvent, index: number, offset: number) {
  const target = index + offset
  if (target < 0 || target >= columns.value.length) return
  const handle = event.currentTarget as HTMLButtonElement
  const order = [...columns.value]
  order.splice(target, 0, ...order.splice(index, 1))
  columns.value = order
  void nextTick(() => handle.focus())
}
function reset() {
  columns.value = defaultColumnOrder.filter(available)
  void changeSettings({ detailColumns: defaultColumnOrder.filter(id => available(id) ? defaultDetailColumns.includes(id) : props.selected.includes(id)) })
}
</script>

<template>
  <Popover>
    <PopoverTrigger as-child>
      <Button variant="outline" size="sm" :aria-label="summary ? t('明细可选列：{columns}', { columns: label }) : undefined">
        <template v-if="summary"><span class="column-label">{{ label }}</span><ChevronDown aria-hidden="true" /></template>
        <template v-else><Columns3 aria-hidden="true" />{{ t('列设置') }}</template>
      </Button>
    </PopoverTrigger>
    <PopoverContent class="choices-popover flex max-h-(--reka-popover-content-available-height) flex-col" align="end" :collision-padding="8">
      <!-- Windows 上 Tauri 接管原生拖放，使用 SortableJS 的指针拖拽。 -->
      <UseSortable v-model="columns" class="overflow-y-auto" :options="{ handle: '.column-handle', forceFallback: true, fallbackTolerance: 3 }">
        <div v-for="(id, index) in columns" :key="id" class="column-option">
          <label class="checkbox-row">
            <Checkbox :model-value="selected.includes(id)" :aria-label="t(detailColumnLabels[id])" @update:model-value="select(id, $event)" />
            {{ t(detailColumnLabels[id]) }}
          </label>
          <Button variant="ghost" size="icon-xs" class="column-handle" :aria-label="t('移动{column}列', { column: t(detailColumnLabels[id]) })"
            aria-keyshortcuts="ArrowUp ArrowDown" @keydown.up.prevent="move($event, index, -1)" @keydown.down.prevent="move($event, index, 1)">
            <GripVertical class="size-4" />
          </Button>
        </div>
      </UseSortable>
      <div class="column-reset"><Button variant="ghost" size="sm" :disabled="!customized" @click="reset"><RotateCcw />{{ t('恢复默认') }}</Button></div>
    </PopoverContent>
  </Popover>
</template>
<style scoped>
.column-label { overflow-wrap: anywhere; white-space: normal; text-align: left; }
.column-option { display: flex; align-items: center; border-radius: 5px; }
.column-option:is(:hover, :focus-within) { background: var(--accent); }
.column-option .checkbox-row { flex: 1; min-height: 28px; }
.column-handle { cursor: grab; touch-action: none; color: var(--muted); }
.column-handle:hover { color: var(--foreground); }
.column-handle:active { cursor: grabbing; }
.column-option.sortable-ghost { background: var(--accent); }
.column-option.sortable-ghost > * { visibility: hidden; }
.column-option.sortable-fallback { background: var(--popover); box-shadow: var(--shadow-md); }
.column-reset { margin-top: 4px; padding-top: 4px; border-top: 1px solid var(--border); }
.column-reset [data-slot=button] { width: 100%; }
</style>

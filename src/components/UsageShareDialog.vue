<script setup lang="ts">
import { computed, nextTick, ref, useTemplateRef, watch, watchEffect } from 'vue'
import { useClipboardItems, useImage, useLocalStorage, usePreferredDark, usePreferredReducedMotion } from '@vueuse/core'
import { UseSortable } from '@vueuse/integrations/useSortable/component'
import Sortable, { type Options } from 'sortablejs'
import { GripVertical } from '@lucide/vue'
import { invoke } from '@tauri-apps/api/core'
import { isDesktop } from '@/lib/app'
import { t } from '@/lib/i18n'
import { modelName } from '@/lib/usage'
import { afterFirst } from '@/lib/usage-filters'
import { median, performanceSamples } from '@/lib/usage-performance'
import { cachedUsage, type UsageFilter, type UsagePage } from '@/lib/usage-query'
import { drawUsageImage, heatmaps, sections, type Heatmap, type Medians, type Ranking, type Section, type ShareUsage } from '@/lib/usage-share'
import type { UsageRecord } from '@/types'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { Dialog, DialogTitle } from '@/components/ui/dialog'
import AppDialogContent from './AppDialogContent.vue'
import SlidingSelection from './SlidingSelection.vue'
import appIcon from '../../src-tauri/icons/128x128.png'

const props = defineProps<ShareUsage & {
  animations: boolean
  filter: UsageFilter
  records: UsageRecord[]
  grouped: (group: string) => Pick<UsagePage['groups'][number], 'first' | 'total'>[]
}>()
const emit = defineEmits<{ close: [] }>()
const open = ref(true)
const defaults = Object.keys(sections) as Section[]
function readSections(raw: string) {
  const ids: unknown = JSON.parse(raw)
  return Array.isArray(ids) ? ids.filter((id): id is Section => defaults.includes(id)) : []
}
const order = useLocalStorage<Section[]>('usage.share.order.v1', defaults, {
  serializer: { read: raw => [...new Set([...readSections(raw), ...defaults])], write: JSON.stringify },
})
const selected = useLocalStorage<Section[]>('usage.share.selected.v1', defaults.slice(0, 4), {
  serializer: { read: readSections, write: JSON.stringify },
})
const theme = useLocalStorage('usage.share.theme.v1', usePreferredDark().value ? 'dark' : 'light')
const style = useLocalStorage<Heatmap>('usage.share.heatmap.v1', 'calendar')
const reduced = usePreferredReducedMotion()
const enabled = computed(() => order.value.filter(id => selected.value.includes(id)))
const canvas = useTemplateRef<HTMLCanvasElement>('canvas')
const preview = useTemplateRef<HTMLElement>('preview')
const error = ref('')
const { state: icon } = useImage({ src: appIcon }, { onError: () => { error.value = t('无法读取分享数据') } })
const ready = ref(false)
const saving = ref(false)
const { copy, copied, isSupported } = useClipboardItems()
let reveal: Section | undefined

const sortOptions: Options = {
  handle: '.grip',
  forceFallback: true,
  fallbackTolerance: 3,
  animation: props.animations && reduced.value !== 'reduce' ? 180 : 0,
  easing: 'cubic-bezier(0.2, 0, 0, 1)',
  onStart() {
    // cloneNode 不保留原生下拉框当前选中的值。
    const select = Sortable.ghost?.querySelector('select')
    if (select) select.value = style.value
  },
  onEnd({ oldIndex, newIndex }) {
    if (oldIndex !== undefined && oldIndex !== newIndex) reveal = order.value[oldIndex]
  },
}

function select(id: Section, checked: boolean | 'indeterminate') {
  if (checked === true) reveal = id
  selected.value = checked === true ? [...selected.value, id] : selected.value.filter(key => key !== id)
}
function move(event: KeyboardEvent, index: number, offset: number) {
  const target = index + offset
  if (target < 0 || target >= order.value.length) return
  const handle = event.currentTarget as HTMLButtonElement
  const items = [...order.value]
  reveal = items[index]
  items.splice(target, 0, ...items.splice(index, 1))
  order.value = items
  void nextTick(() => handle.focus())
}

async function ranking(group: 'model' | 'project'): Promise<Ranking> {
  const query = { filter: props.filter, group, page: 1, pageSize: 3, sort: 'tokens', descending: true }
  const rows = isDesktop
    ? (await cachedUsage<UsagePage>('get_usage_page', { query }, 'share-' + group)).groups
    : props.grouped(group).sort((a, b) => b.total.tokens - a.total.tokens).slice(0, 3)
  return rows.map(({ first, total }, index) => ({
    name: group === 'project' ? t('项目 {number}', { number: String(index + 1).padStart(2, '0') }) : modelName(first.model),
    tokens: total.tokens,
  }))
}
async function medians(): Promise<Medians> {
  if (isDesktop) return cachedUsage<Medians>('usage_medians', { filter: { ...props.filter, afterFirst: afterFirst.value } })
  const { waits, speeds } = performanceSamples(props.records, afterFirst.value)
  return [median(waits), median(speeds)]
}

watch(style, () => { reveal = 'activity' })
watchEffect(onCleanup => {
  const target = canvas.value, image = icon.value
  if (!target || !image) return
  const ids = enabled.value
  const data = {
    total: props.total, unpricedTokens: props.unpricedTokens, costs: props.costs, buckets: props.buckets,
    byHour: props.byHour, service: props.filter.service, afterFirst: afterFirst.value,
    model: props.filter.model === 'all' ? '' : modelName(props.filter.model),
  }
  const light = theme.value === 'light', layout = style.value
  let current = true
  onCleanup(() => { current = false })
  ready.value = false
  error.value = ''
  Promise.all([
    ids.includes('models') ? ranking('model') : [],
    ids.includes('projects') ? ranking('project') : [],
    ids.includes('performance') ? medians() : null,
  ]).then(([models, projects, times]) => {
    if (!current) return
    const ends = drawUsageImage(target, image, { ...data, models, projects, medians: times ?? [null, null] }, ids, light, layout)
    const end = reveal && ends.get(reveal)
    const view = preview.value
    if (view && end) view.scrollTop = end * target.clientWidth / 800 - view.clientHeight
    reveal = undefined
    ready.value = true
  }).catch(() => { if (current) error.value = t('无法读取分享数据') })
})

function png() {
  return new Promise<Blob>((resolve, reject) => canvas.value!.toBlob(blob => blob ? resolve(blob) : reject()))
}
async function save() {
  saving.value = true
  error.value = ''
  await png().then(async blob => {
    if (isDesktop) {
      await invoke('save_usage_png', new Uint8Array(await blob.arrayBuffer()))
      return
    }
    const link = document.createElement('a')
    link.download = 'codex-quota-usage.png'
    link.href = URL.createObjectURL(blob)
    link.click()
    setTimeout(() => URL.revokeObjectURL(link.href), 0)
  }).catch(() => { error.value = t('无法保存图片') })
  saving.value = false
}
function copyImage() {
  error.value = ''
  const failed = () => { error.value = t('无法复制图片，请保存 PNG。') }
  if (!isSupported.value || !window.ClipboardItem) return failed()
  void copy([new ClipboardItem({ 'image/png': png() })]).catch(failed)
}
</script>

<template>
  <Dialog v-model:open="open">
    <AppDialogContent class="share-dialog" :aria-describedby="undefined" @close-auto-focus="emit('close')">
      <DialogTitle>{{ t('分享用量') }}</DialogTitle>
      <div class="share-body">
        <div ref="preview" class="preview" :aria-busy="!ready"><canvas ref="canvas" :aria-label="t('分享用量')" /></div>
        <div class="options">
          <h3>{{ t('图片主题') }}</h3>
          <SlidingSelection v-slot="{ highlight }" class="segmented equal-options" :selection="theme" role="radiogroup" :aria-label="t('图片主题')">
            <component :is="highlight ? 'span' : 'label'" v-for="item in ['light', 'dark']" :key="item" class="segment-option" :data-selected="theme === item">
              <input v-if="!highlight" v-model="theme" class="sr-only" type="radio" name="image-theme" :value="item" />{{ t(item === 'light' ? '浅色' : '深色') }}
            </component>
          </SlidingSelection>
          <h3>{{ t('展示内容') }}</h3>
          <UseSortable v-model="order" :options="sortOptions">
            <div v-for="(id, i) in order" :key="id" class="option">
              <Button variant="ghost" size="icon-xs" class="grip" :aria-label="t('移动{module}', { module: t(sections[id]) })"
                aria-keyshortcuts="ArrowUp ArrowDown" @keydown.up.prevent="move($event, i, -1)" @keydown.down.prevent="move($event, i, 1)"><GripVertical /></Button>
              <label class="checkbox-row"><Checkbox :model-value="selected.includes(id)" @update:model-value="select(id, $event)" />{{ t(sections[id]) }}</label>
              <NativeSelect v-if="id === 'activity'" v-model="style" :aria-label="t('热力图样式')" :disabled="!selected.includes(id)">
                <NativeSelectOption v-for="(label, key) in heatmaps" :key :value="key">{{ t(label) }}</NativeSelectOption>
              </NativeSelect>
            </div>
          </UseSortable>
          <div v-if="error" role="alert" class="text-destructive">{{ error }}</div>
          <footer>
            <Button variant="outline" size="sm" :disabled="!ready || saving" @click="save">{{ t('保存 PNG') }}</Button>
            <Button size="sm" :disabled="!ready" @click="copyImage">{{ copied ? t('已复制') : t('复制图片') }}</Button>
          </footer>
        </div>
      </div>
    </AppDialogContent>
  </Dialog>
</template>

<style scoped>
.share-body { display: grid; grid-template-columns: minmax(0, 1fr) 232px; gap: 20px; height: min(550px, 100vh - 106px); }
.preview, .options { min-height: 0; overflow: auto; scrollbar-width: thin; }
.preview { background: var(--secondary); border-radius: 10px; }
canvas { width: 100%; border-radius: 10px; }
.options { display: flex; flex-direction: column; gap: 8px; }
.options h3 { color: var(--muted); font-size: 13px; }
.segmented { margin-bottom: 8px; }
.segmented :deep(.selection-items) { flex: 1; }
.option { display: flex; gap: 5px; align-items: center; border-radius: 6px; min-height: 36px; }
.option:is(:hover, :focus-within, .sortable-ghost) { background: var(--accent); }
.option.sortable-ghost > * { opacity: .25; }
.option.sortable-fallback { background: var(--popover); box-shadow: var(--shadow-md); }
.grip { cursor: grab; touch-action: none; color: var(--muted); }
.grip:active { cursor: grabbing; }
.checkbox-row { flex: 1; min-height: 32px; }
footer { margin-top: auto; display: flex; gap: 8px; }
footer button { flex: 1; }
</style>

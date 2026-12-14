<script setup lang="ts">
import { computed, ref, useTemplateRef, watch } from 'vue'
import { Check, ChevronDown } from '@lucide/vue'
import { ListboxContent, ListboxItem, ListboxRoot } from 'reka-ui'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import { locale, t } from '@/lib/i18n'
import { dateTimeKey, shiftDay } from '@/lib/usage'
import { parseUsageDateTime, usageRanges } from '@/lib/usage-filters'

const props = defineProps<{ range: { from: number; to: number; days: number } }>()
const period = defineModel<typeof usageRanges[number]['value']>({ required: true })
const customRange = defineModel<{ from: number; to: number }>('customRange', { required: true })
const open = ref(false)
const options = useTemplateRef('options')
const draftPeriod = ref(period.value)
const draftRange = ref<typeof customRange.value | null>(null)
const start = ref('')
const end = ref('')
watch(open, visible => {
  if (visible) {
    draftPeriod.value = period.value
    draftRange.value = customRange.value
    start.value = dateTimeKey(new Date(customRange.value.from * 1000), true)
    end.value = dateTimeKey(new Date(customRange.value.to * 1000), true)
    return
  }
  if (draftPeriod.value === 'custom') {
    if (!draftRange.value) return
    customRange.value = draftRange.value
  }
  period.value = draftPeriod.value
})
function updateDraftRange() {
  const from = parseUsageDateTime(start.value), to = parseUsageDateTime(end.value)
  draftRange.value = from !== null && to !== null && from < to ? { from, to } : null
}

const label = computed(() => {
  if (period.value === 'custom') {
    const format = new Intl.DateTimeFormat(locale.value, { month: 'numeric', day: 'numeric' })
    return `${format.format(customRange.value.from * 1000)}–${format.format(customRange.value.to * 1000)}`
  }
  return t(usageRanges.find(item => item.value === period.value)!.label)
})
const fullDates = computed(() => {
  if (draftPeriod.value === 'all' || draftPeriod.value === 'custom') return ''
  const first = new Date(props.range.from * 1000)
  if (draftPeriod.value === '24h') {
    const format = new Intl.DateTimeFormat(locale.value, { year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit' })
    return `${format.format(first)} — ${format.format(props.range.to * 1000)}`
  }
  const from = first.toLocaleDateString(locale.value)
  const to = shiftDay(first, props.range.days - 1).toLocaleDateString(locale.value)
  return from === to ? from : `${from} — ${to}`
})
</script>

<template>
  <Popover v-model:open="open">
    <PopoverTrigger as-child>
      <Button variant="outline" size="sm" class="usage-period-trigger min-w-20 justify-between border-input bg-card font-normal tabular-nums shadow-none dark:bg-card" :aria-label="`${t('时间范围')} · ${label}`">
        <span class="truncate">{{ label }}</span><ChevronDown class="opacity-50" aria-hidden="true" />
      </Button>
    </PopoverTrigger>
    <PopoverContent align="start" :side-offset="5" class="usage-period-menu" :class="{ 'custom-period-menu': draftPeriod === 'custom' }" :aria-label="t('时间范围')" @open-auto-focus.prevent="options?.highlightSelected()">
      <ListboxRoot ref="options" v-model="draftPeriod" selection-behavior="replace">
        <ListboxContent :aria-label="t('时间范围')">
          <template v-for="item in usageRanges" :key="item.value">
            <hr v-if="item.value === 'custom'" class="my-1" aria-hidden="true" />
            <ListboxItem v-slot="{ selected }" as="button" type="button" class="usage-period-option" :value="item.value" @select="open = item.value === 'custom'">
              <span>{{ t(item.label) }}<small v-if="selected && fullDates">{{ fullDates }}</small></span>
              <Check v-if="selected" :size="14" aria-hidden="true" />
            </ListboxItem>
          </template>
        </ListboxContent>
      </ListboxRoot>
      <div v-if="draftPeriod === 'custom'" class="usage-custom-dates">
        <label>{{ t('开始') }}<Input v-model="start" type="datetime-local" data-size="sm" step="any" :max="end" required :aria-invalid="!draftRange" :aria-describedby="!draftRange ? 'usage-range-error' : undefined" @update:model-value="updateDraftRange" /></label>
        <label>{{ t('结束') }}<Input v-model="end" type="datetime-local" data-size="sm" step="any" :min="start" required :aria-invalid="!draftRange" :aria-describedby="!draftRange ? 'usage-range-error' : undefined" @update:model-value="updateDraftRange" /></label>
        <p v-if="!draftRange" id="usage-range-error" class="text-destructive" role="alert">{{ t('请输入完整的开始、结束时间，且结束时间须晚于开始时间。') }}</p>
      </div>
    </PopoverContent>
  </Popover>
</template>

<style scoped>
.usage-period-menu { width: 225px; padding: 4px; font-size: 12px; line-height: 18px; }
.custom-period-menu { width: 252px; }
.usage-period-option { display: flex; width: 100%; min-height: 27px; align-items: center; justify-content: space-between; gap: 8px; padding: 4px 8px; border-radius: 4px; text-align: start; cursor: pointer; }
.usage-period-option:hover, .usage-period-option[aria-selected=true] { background: var(--secondary); }
.usage-period-option[aria-selected=true] { font-weight: 600; }
.usage-period-option small { display: block; color: var(--muted); font-size: 11px; line-height: 16px; font-weight: 400; font-variant-numeric: tabular-nums; }
.usage-custom-dates { display: grid; gap: 6px; padding: 7px 5px 3px; }
.usage-custom-dates label { display: grid; grid-template-columns: auto minmax(0, 1fr); align-items: center; gap: 8px; }
</style>

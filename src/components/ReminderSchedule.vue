<script setup lang="ts">
import { computed, nextTick, ref, useTemplateRef, watch } from 'vue'
import { locale, t } from '@/lib/i18n'
import { Plus, X } from '@lucide/vue'
import { actionError, changeSettings } from '@/lib/app'
import { Button } from '@/components/ui/button'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { Popover, PopoverAnchor, PopoverContent } from '@/components/ui/popover'

const props = defineProps<{
  id: string
  labelledby: string
  minutes: number[]
  setting: 'resetCreditReminderMinutes' | 'quotaResetReminderMinutes'
  disabled: boolean
}>()
const open = ref(false)
const editing = ref<number | null>(null)
const amount = ref(1)
const unit = ref(60)
const error = ref<'' | '请输入有效的正整数时间。' | '已有相同的提醒时间。'>('')
const saving = ref(false)
const focusTarget = ref<HTMLButtonElement | null>(null)
const savedMinutes = ref<number | null>(null)
const interactedOutside = ref(false)
const listElement = useTemplateRef<HTMLUListElement>('listElement')
const units = [
  { value: 1440, unit: 'day' },
  { value: 60, unit: 'hour' },
  { value: 1, unit: 'minute' },
] as const
const unitNames = computed(() => new Intl.DisplayNames(locale.value, { type: 'dateTimeField' }))

function timeText(minutes: number) {
  const selected = units.find(unit => minutes % unit.value === 0)!
  return new Intl.NumberFormat(locale.value, { style: 'unit', unit: selected.unit, unitDisplay: 'long' }).format(minutes / selected.value)
}
function edit(minutes: number | null, event: MouseEvent) {
  focusTarget.value = event.currentTarget as HTMLButtonElement
  savedMinutes.value = null
  interactedOutside.value = false
  editing.value = minutes
  const value = minutes ?? [1440, 300, 120, 60, 30, 10, 5, 1].find(value => !props.minutes.includes(value)) ?? 1
  unit.value = units.find(unit => value % unit.value === 0)!.value
  amount.value = value / unit.value
  error.value = ''
  open.value = true
}
async function restoreFocus(event: Event) {
  event.preventDefault()
  await nextTick()
  if (props.disabled || interactedOutside.value) return
  const editedButton = savedMinutes.value != null ? listElement.value?.querySelector<HTMLButtonElement>(`[data-edit-minutes="${savedMinutes.value}"]`) : null
  const target = editedButton ?? (focusTarget.value?.isConnected ? focusTarget.value : document.getElementById(`${props.id}-add`))
  target?.focus()
}
async function save() {
  const minutes = amount.value * unit.value
  if (!Number.isInteger(amount.value) || amount.value <= 0 || minutes > 4294967295) {
    error.value = '请输入有效的正整数时间。'
    return
  }
  const values = props.minutes.filter(value => value !== editing.value)
  if (values.includes(minutes)) {
    error.value = '已有相同的提醒时间。'
    return
  }
  saving.value = true
  await changeSettings({ [props.setting]: [...values, minutes].sort((a, b) => b - a) })
  saving.value = false
  if (!actionError.value) {
    savedMinutes.value = minutes
    open.value = false
  }
}
async function remove(minutes: number) {
  const index = props.minutes.indexOf(minutes)
  saving.value = true
  await changeSettings({ [props.setting]: props.minutes.filter(value => value !== minutes) })
  saving.value = false
  await nextTick()
  if (props.disabled) return
  const nextMinutes = props.minutes[Math.min(Math.max(0, index), props.minutes.length - 1)]
  const selector = props.minutes.length > 1 ? `[data-remove-minutes="${nextMinutes}"]` : `[data-edit-minutes="${nextMinutes}"]`
  const nextButton = nextMinutes != null ? listElement.value?.querySelector<HTMLButtonElement>(selector) : null
  ;(nextButton ?? document.getElementById(`${props.id}-add`))?.focus()
}
watch(() => props.disabled, disabled => { if (disabled) open.value = false })
</script>

<template>
  <Popover v-model:open="open">
    <PopoverAnchor as-child>
      <div class="reminder-schedule">
        <ul ref="listElement" class="reminder-times" :aria-labelledby="labelledby">
          <li v-for="minutes in minutes" :key="minutes" class="reminder-time">
            <Button type="button" variant="ghost" size="sm" :data-edit-minutes="minutes" :disabled="disabled || saving" :aria-label="t('修改提前 {time} 的提醒', { time: timeText(minutes) })" @click="edit(minutes, $event)">{{ t('提前 {time}', { time: timeText(minutes) }) }}</Button>
            <Button type="button" variant="ghost" size="icon-xs" :data-remove-minutes="minutes" :disabled="disabled || saving || props.minutes.length === 1" :aria-label="t('删除提前 {time} 的提醒', { time: timeText(minutes) })" @click="remove(minutes)"><X :size="12" /></Button>
          </li>
        </ul>
        <Button :id="`${id}-add`" type="button" variant="ghost" size="sm" :disabled="disabled || saving" @click="edit(null, $event)"><Plus :size="14" />{{ t('添加提醒') }}</Button>
      </div>
    </PopoverAnchor>
    <PopoverContent align="start" class="reminder-popover" @close-auto-focus="restoreFocus" @interact-outside="interactedOutside = true">
      <form @submit.prevent="save">
        <label :for="`${id}-amount`">{{ t('提前时间') }}</label>
        <div class="reminder-inputs">
          <input :id="`${id}-amount`" v-model.number="amount" type="number" min="1" :max="Math.floor(4294967295 / unit)" step="1" required :disabled="saving" :aria-invalid="!!error" :aria-describedby="error ? `${id}-error` : undefined" @input="error = ''" />
          <NativeSelect :model-value="unit" :aria-label="t('时间单位')" :disabled="saving" data-size="default" @change="unit = Number(($event.target as HTMLSelectElement).value); error = ''"><NativeSelectOption v-for="unit in units" :key="unit.value" :value="unit.value">{{ unitNames.of(unit.unit) }}</NativeSelectOption></NativeSelect>
        </div>
        <p v-if="error" :id="`${id}-error`" class="reminder-error" role="alert">{{ t(error) }}</p>
        <div class="dialog-actions"><Button type="button" variant="outline" size="sm" :disabled="saving" @click="open = false">{{ t('取消') }}</Button><Button type="submit" size="sm" :disabled="saving">{{ t('保存') }}</Button></div>
      </form>
    </PopoverContent>
  </Popover>
</template>

<style scoped>
.reminder-schedule, .reminder-times, .reminder-time { display: flex; align-items: center; }
.reminder-schedule { flex-wrap: wrap; gap: 6px; }
.reminder-times { flex-wrap: wrap; gap: 6px; margin: 0; padding: 0; list-style: none; }
.reminder-time { height: 28px; border: 1px solid var(--border); border-radius: 6px; padding-right: 2px; gap: 1px; font-variant-numeric: tabular-nums; }
.reminder-time > :deep([data-slot=button][data-size=sm]) { height: 26px; padding: 2px 7px 2px 9px; border-radius: 5px 3px 3px 5px; }
.reminder-time > :deep([data-slot=button][data-size=icon-xs]) { width: 22px; height: 22px; border-radius: 4px; }
.reminder-popover { width: 260px; }
.reminder-inputs { display: flex; gap: 8px; margin-top: 8px; }
.reminder-inputs input { width: 100%; min-width: 0; font-variant-numeric: tabular-nums; }
.reminder-error { margin-top: 8px; color: var(--destructive); font-size: 12px; }
</style>

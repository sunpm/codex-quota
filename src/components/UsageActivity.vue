<script setup lang="ts">
import { computed, ref } from 'vue'
import { CalendarDays } from '@lucide/vue'
import { groupBy } from '@pmun/utils'
import { dayKey, shiftDay, startOfDay, summarize, summaryMoney } from '@/lib/usage'
import { locale, t } from '@/lib/i18n'
import type { UsageRecord, UsageSummary } from '@/types'

const props = defineProps<{ records: UsageRecord[]; activity?: UsageSummary[]; now: number }>()
const emit = defineEmits<{ select: [from: number, to: number] }>()
const hover = ref('')
const focus = ref('')
const today = computed(() => startOfDay(new Date(props.now * 1000)))
const first = computed(() => shiftDay(today.value, -370))
const days = computed(() => {
  const byDay = groupBy(props.records.filter(row => row.date >= first.value.getTime() / 1000), row => dayKey(new Date(row.date * 1000)))
  const dates = new Intl.DateTimeFormat(locale.value, { year: 'numeric', month: 'short', day: 'numeric' })
  return Array.from({ length: 371 }, (_, index) => {
    const date = shiftDay(first.value, index)
    const key = dayKey(date)
    const total = props.activity?.[index] ?? summarize(byDay[key] ?? [])
    const value = total.count ? `${total.tokens.toLocaleString(locale.value)} Tokens · ${summaryMoney(total)}` : t('无记录')
    return { key, date, tokens: total.tokens, label: `${dates.format(date)} · ${value}` }
  })
})
const hoverLabel = computed(() => hover.value && days.value.find(day => day.key === hover.value)?.label)
const weeks = computed(() => {
  const offset = (first.value.getDay() + 6) % 7
  const peak = Math.max(1, ...days.value.map(day => day.tokens))
  const count = Math.ceil((days.value.length + offset) / 7)
  return Array.from({ length: count }, (_, index) => {
    const start = index * 7 - offset
    const cells = days.value.slice(Math.max(0, start), start + 7)
    const month = cells.find(day => day.date.getDate() === 1)
    return {
      month: month && index < count - 1 ? month.date.toLocaleDateString(locale.value, { month: 'short' }) : '',
      days: cells.map(day => ({ ...day, level: Math.ceil((day.tokens / peak) ** .55 * 4) })),
    }
  })
})
const weekdays = computed(() => locale.value === 'en' ? ['M', '', 'W', '', 'F', '', 'S'] : ['一', '', '三', '', '五', '', '日'])
const focusedDay = computed(() => focus.value || dayKey(today.value))
function move(event: KeyboardEvent) {
  const offset = { ArrowLeft: -7, ArrowRight: 7, ArrowDown: 1, ArrowUp: -1 }[event.key]
  if (!offset) return
  event.preventDefault()
  const cells = Array.from((event.currentTarget as HTMLElement).querySelectorAll('button'))
  cells[cells.indexOf(event.target as HTMLButtonElement) + offset]?.focus()
}
</script>

<template>
  <section class="surface annual">
    <header>
      <h2><CalendarDays />{{ t('Token 活动') }}</h2>
      <span>{{ hoverLabel || t('过去一年') }}</span>
      <div class="scale">{{ t('低') }}<i v-for="i in 5" :key="i" :data-level="i - 1" />{{ t('高') }}</div>
    </header>
    <div class="calendar" @mouseleave="hover = ''" @keydown="move" @focusout="hover = ''">
      <div class="weekdays"><span /><span v-for="(name, i) in weekdays" :key="i">{{ name }}</span></div>
      <div v-for="week in weeks" :key="week.days[0].key" class="week">
        <span>{{ week.month }}</span>
        <button v-for="day in week.days" :key="day.key" :data-level="day.level" :aria-label="day.label"
          :style="{ gridRow: (day.date.getDay() + 6) % 7 + 2 }" :tabindex="day.key === focusedDay ? 0 : -1"
          @focus="focus = day.key; hover = day.key" @mouseenter="hover = day.key"
          @click="emit('select', day.date.getTime() / 1000, shiftDay(day.date, 1).getTime() / 1000)" />
      </div>
    </div>
  </section>
</template>

<style scoped>
.annual { padding: 14px 16px; color: var(--muted); }
header, .scale, .calendar { display: flex; align-items: center; gap: 3px; }
header { flex-wrap: wrap; font-size: 12px; gap: 10px; margin-bottom: 8px; }
header > span { margin-right: auto; }
.scale { font-size: 11px; }
.scale i { width: 10px; height: 10px; border-radius: 2px; }
.calendar { font-size: 10px; align-items: stretch; }
.weekdays, .week { display: grid; grid-template-rows: 17px repeat(7, 1fr); gap: 3px; align-items: center; }
.weekdays { width: 20px; text-align: center; line-height: 1; }
.week { flex: 1; min-width: 0; grid-template-columns: minmax(0, 1fr); }
.week span { white-space: nowrap; }
.week button { width: 100%; aspect-ratio: 1; border-radius: 2px; }
.week button:hover, .week button:focus-visible { outline: 2px solid var(--foreground); outline-offset: -1px; }
[data-level="0"] { background: var(--secondary); }
[data-level="1"] { background: var(--heat-1); }
[data-level="2"] { background: var(--heat-2); }
[data-level="3"] { background: var(--heat-3); }
[data-level="4"] { background: var(--heat-4); }
@container overview (width < 700px) {
  header { font-size: 11px; }
  .calendar, .weekdays, .week { gap: 2px; }
}
</style>

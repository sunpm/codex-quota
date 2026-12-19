<script setup lang="ts">
import { computed, ref, shallowRef, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { Clock3, Database, Wallet } from '@lucide/vue'
import type { AppSnapshot, SessionCosts, UsageRecord } from '@/types'
import { isPreview } from '@/lib/app'
import { locale, t } from '@/lib/i18n'
import { previewSessionCosts } from '@/lib/preview'
import { billingTierLabel, costParts, tokenCategories, tokenParts, costTooltip, modelName, money, percent, summarize, summaryMoney } from '@/lib/usage'
import SessionBreakdown from './SessionBreakdown.vue'
import SessionTimeline from './SessionTimeline.vue'

const props = defineProps<{ records: UsageRecord[]; state: AppSnapshot }>()
const records = computed(() => [...props.records].sort((a, b) => a.date - b.date))
const total = computed(() => summarize(records.value))
const selectedId = ref('')
const index = computed(() => {
  const selected = records.value.findIndex(record => record.id === selectedId.value)
  return selected < 0 ? records.value.length - 1 : selected
})
const parts = computed(tokenCategories)
const timing = computed(() => {
  const spans = []
  const speeds: number[] = []
  let duration = 0, waiting = 0
  for (const [i, record] of records.value.entries()) {
    if (record.speed !== null) speeds.push(record.speed)
    const { estimatedDuration: seconds, estimatedFirstToken: first } = record
    if (seconds == null || seconds <= 0) continue
    if (first == null || first > seconds) continue
    spans.push({ id: record.id, index: i, seconds, first })
    duration += seconds
    waiting += first
  }
  speeds.sort((a, b) => a - b)
  const middle = Math.floor(speeds.length / 2)
  const speed = speeds.length === 0 ? null : speeds.length % 2 ? speeds[middle] : (speeds[middle - 1] + speeds[middle]) / 2
  const after = duration - waiting
  return {
    spans, duration, speed,
    parts: [
      { label: t('等待首字'), color: '#ed3986', value: waiting, text: '≈' + waiting.toFixed(1) + ' s' },
      { label: t('首字后耗时'), color: '#9354fa', value: after, text: '≈' + after.toFixed(1) + ' s' },
    ],
  }
})
function elapsed(seconds: number) {
  if (seconds < 60) return +seconds.toFixed(1) + 's'
  const rounded = Math.round(seconds)
  return Math.floor(rounded / 60) + 'm' + String(rounded % 60).padStart(2, '0') + 's'
}

const costs = shallowRef<SessionCosts>()
const costError = ref(false)
watch(records, async (rows, _, onCleanup) => {
  costs.value = undefined
  costError.value = false
  const priced = rows.filter(record => record.cost !== null)
  if (!priced.length) return
  if (isPreview) {
    costs.value = previewSessionCosts(priced)
    return
  }
  let current = true
  onCleanup(() => { current = false })
  await invoke<SessionCosts>('usage_cost_totals', { recordIds: priced.map(record => record.id) }).then(
    result => { if (current) costs.value = result },
    () => { if (current) costError.value = true },
  )
}, { immediate: true })

const amounts = computed(() => costParts(total.value, costs.value))
const pricing = computed(() => {
  const first = records.value[0]
  if (!records.value.every(record => record.model === first.model)) return ''
  const model = modelName(first.model)
  if (first.service !== 'codex' || !records.value.every(record => record.serviceTier === first.serviceTier && record.serviceTierReported === first.serviceTierReported)) return model
  return model + ' · ' + billingTierLabel(first)
})
</script>

<template>
  <div class="session-analysis">
    <section class="surface">
      <header>
        <h2><Database />{{ t('Token 统计') }}</h2>
        <span :title="t('缓存命中 ÷ 全部输入')">{{ t('缓存命中率') }} <strong>{{ percent(total.hitRate) }}</strong></span>
      </header>
      <SessionBreakdown :total="total.tokens" :title="total.tokens.toLocaleString(locale)"
        :label="total.incomplete ? t('已知用量') : t('总用量')" :parts="tokenParts(total)" />
    </section>

    <section v-if="timing.spans.length" class="surface">
      <header>
        <h2><Clock3 />{{ t('耗时统计') }}</h2>
        <span v-if="timing.spans.length < records.length">{{ t('已计时 {timed}/{count} 条', { timed: timing.spans.length, count: records.length }) }}</span>
        <span>{{ t('速度中位数') }} <strong>{{ timing.speed === null ? '—' : '≈' + timing.speed.toFixed(1) + ' tok/s' }}</strong></span>
      </header>
      <SessionBreakdown :total="timing.duration" :label="t('估算耗时')" :parts="timing.parts">
        {{ elapsed(timing.duration) }}
      </SessionBreakdown>
      <div class="time-strip" role="group" :aria-label="t('耗时统计')" :style="{ '--wait': timing.parts[0].color, '--after': timing.parts[1].color }">
        <label v-for="span in timing.spans" :key="span.id" :style="{ flexGrow: span.seconds }"
          :title="t('第 {index} 条记录', { index: span.index + 1 }) + ' · ≈' + span.seconds.toFixed(1) + ' s'">
          <input class="sr-only" type="radio" name="session-time" :checked="span.index === index"
            :aria-label="t('第 {index} 条记录', { index: span.index + 1 })" @change="selectedId = span.id" />
          <i :style="{ width: span.first / span.seconds * 100 + '%' }" />
        </label>
      </div>
      <div class="time-scale"><span v-for="tick in [0, 1, 2, 3, 4]" :key="tick">{{ tick ? elapsed(timing.duration * tick / 4) : 0 }}</span></div>
    </section>

    <section class="surface">
      <header>
        <h2><Wallet />{{ t('估算费用') }}</h2>
        <span>{{ pricing }}</span>
      </header>
      <div class="cost-total">
        <strong :class="{ 'unpriced-text': !total.priced }" :title="costTooltip(total)">{{ summaryMoney(total) }}</strong>
        <span>{{ t('API 等价估算') }} · {{ t('已计价 {priced}/{count} 条', { priced: total.priced, count: total.count }) }}</span>
      </div>
      <div v-if="costError" role="alert" class="unpriced-text">{{ t('分项费用读取失败') }}</div>
      <template v-else-if="costs">
        <div v-if="Number(total.amount)" class="cost-strip" aria-hidden="true">
          <i v-for="part in amounts" :key="part.kind" :style="{ flexGrow: part.share ?? 0, background: part.color }" />
        </div>
        <dl class="cost-items">
          <div v-for="part in amounts" :key="part.kind">
            <dt><i :style="{ background: part.color }" />{{ part.label }}</dt>
            <dd>{{ part.value === null ? '—' : money(part.value) }}</dd>
            <dd>{{ percent(part.share) }}</dd>
          </div>
        </dl>
      </template>
    </section>

    <SessionTimeline :records :index :parts :state @select="selectedId = records[$event].id" />
  </div>
</template>

<style scoped>
.session-analysis { display: grid; gap: 10px; flex: none; min-width: 0; font-variant-numeric: tabular-nums; container-type: inline-size; }
.session-analysis :deep(.surface) { padding: 14px 16px; min-width: 0; }
.session-analysis :deep(header), .cost-total, .time-scale { display: flex; align-items: center; justify-content: space-between; gap: 10px; color: var(--muted); }
.session-analysis :deep(header) { margin-bottom: 12px; }
.session-analysis :deep(h2), dt { display: flex; gap: 7px; align-items: center; color: var(--foreground); font-weight: 600; }
.session-analysis :deep(h2) { font-size: 14px; }
.session-analysis :deep(h2 svg) { width: 16px; height: 16px; color: var(--muted); }
header strong { color: var(--foreground); font-weight: 500; }
.time-strip, .cost-strip { display: flex; margin-top: 12px; height: 15px; border-radius: 4px; overflow: hidden; }
.time-strip label { position: relative; flex-basis: 0; min-width: 0; background: var(--after); cursor: pointer; }
.time-strip label:hover { filter: brightness(1.2); }
.time-strip label:has(:checked)::after { content: ''; position: absolute; inset: auto 0 0; height: 3px; background: var(--foreground); }
.time-strip label:has(:focus-visible) { outline: 2px solid var(--foreground); outline-offset: -2px; }
.time-strip i { display: block; height: 100%; background: var(--wait); }
.time-scale { margin-top: 5px; font-size: 11px; }
.cost-total { align-items: baseline; font-size: 12px; }
.cost-total strong { font-size: 22px; line-height: 1.2; }
.cost-total strong:not(.unpriced-text) { color: var(--foreground); }
.cost-strip { margin-top: 8px; }
.cost-items { display: grid; gap: 10px 24px; grid-template-columns: repeat(4, minmax(0, 1fr)); margin-top: 12px; font-size: 12px; }
.cost-items > div { display: grid; grid-template-columns: 1fr auto auto; align-items: center; gap: 8px; }
dt i { width: 10px; height: 10px; border-radius: 2px; }
dd:last-child { color: var(--muted); text-align: right; }
@container (width < 1000px) {
  .cost-items { grid-template-columns: repeat(2, minmax(0, 1fr)); }
}
</style>

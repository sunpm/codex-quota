<script setup lang="ts">
import { computed, ref } from 'vue'
import { ChevronRight } from '@lucide/vue'
import { isDesktop } from '@/lib/app'
import { locale, t } from '@/lib/i18n'
import { previewCostBreakdown } from '@/lib/preview'
import { modelName, percent, serviceName, tokenCount, unpricedReasons, type Summary } from '@/lib/usage'
import { cachedUsage, useUsageQuery, type UnpricedModel, type UsageFilter } from '@/lib/usage-query'
import type { AppSnapshot, UsageRecord } from '@/types'
import TableHeaderHelp from './TableHeaderHelp.vue'
import UsageDetailDialog from './UsageDetailDialog.vue'

const props = defineProps<{
  state: AppSnapshot
  filter: UsageFilter
  total: Summary
  unpricedTokens: number
  records: UsageRecord[]
}>()
type Reason = UnpricedModel['reason']
const expanded = ref(new Set<Reason>())
const selected = ref<UnpricedModel>()
const native = useUsageQuery(() => cachedUsage<UnpricedModel[]>('get_unpriced_models', { filter: props.filter }))
const preview = computed(() => {
  const models = new Map<string, UnpricedModel & { tokens: number; records: UsageRecord[] }>()
  for (const record of props.records) {
    if (record.cost !== null) continue
    const reason = previewCostBreakdown(record).unpricedReason!
    const { service, model } = record
    const key = `${reason}:${service}:${model}`
    const item = models.get(key) ?? { service, model, reason, tokens: 0, count: 0, records: [] as UsageRecord[] }
    item.tokens += tokenCount(record)
    item.count++
    item.records.push(record)
    models.set(key, item)
  }
  return models
})
const groups = computed(() => {
  const byReason = new Map<Reason, { reason: Reason; tokens: number | null; count: number; models: UnpricedModel[] }>()
  for (const item of isDesktop ? native.value ?? [] : preview.value.values()) {
    const group = byReason.get(item.reason) ?? { reason: item.reason, tokens: null, count: 0, models: [] as UnpricedModel[] }
    if (item.tokens !== null) group.tokens = (group.tokens ?? 0) + item.tokens
    group.count += item.count
    group.models.push(item)
    byReason.set(item.reason, group)
  }
  const byTokens = (a: { tokens: number | null }, b: { tokens: number | null }) => (b.tokens ?? -1) - (a.tokens ?? -1)
  const result = [...byReason.values()].sort(byTokens)
  for (const group of result) group.models.sort(byTokens)
  return result.map(group => ({ ...group, share: share(group.tokens) }))
})
const detail = computed(() => {
  if (!selected.value) return
  const { reason, service, model } = selected.value
  const key = `${service}:${model}`
  return {
    key, reason, title: `${serviceName(service)} · ${modelName(model)} · ${t(unpricedReasons[reason])}`,
    records: isDesktop ? [] : preview.value.get(`${reason}:${key}`)!.records,
  }
})
function share(tokens: number | null) {
  return tokens === null || !props.unpricedTokens ? null : tokens / props.unpricedTokens
}
function toggle(reason: Reason) {
  if (expanded.value.has(reason)) expanded.value.delete(reason)
  else expanded.value.add(reason)
}
</script>

<template>
  <section class="surface unpriced">
    <div class="section-heading">
      <div class="flex items-center gap-1"><h2>{{ t('未定价原因') }}</h2><TableHeaderHelp metric="pricing" /></div>
      <span>
        {{ t('已计价 {priced}/{count} 条', { priced: total.priced.toLocaleString(locale), count: total.count.toLocaleString(locale) }) }} ·
        <span class="unpriced-text">{{ unpricedTokens || groups.some(group => group.tokens !== null)
          ? t('未定价 {tokens} Tokens · {count} 条', { tokens: unpricedTokens.toLocaleString(locale), count: total.unpriced.toLocaleString(locale) })
          : t('{count} 条未定价', { count: total.unpriced.toLocaleString(locale) }) }}</span>
      </span>
    </div>
    <div v-if="groups.length" class="table-scroll">
      <table>
        <thead><tr>
          <th>{{ t('原因 / 服务与模型') }}</th><th class="number">{{ t('已知 Tokens') }}</th>
          <th class="number">{{ t('未定价 Token 占比') }}</th><th class="number">{{ t('记录数') }}</th>
        </tr></thead>
        <tbody v-for="group in groups" :key="group.reason">
          <tr>
            <td><button class="table-link" :aria-expanded="expanded.has(group.reason)" @click="toggle(group.reason)">
              <ChevronRight :size="14" aria-hidden="true" />{{ t(unpricedReasons[group.reason]) }}
            </button></td>
            <td class="number">{{ group.tokens?.toLocaleString(locale) ?? '—' }}</td>
            <td class="number">
              <div class="share">
                <span v-if="group.share !== null" class="track"><i :style="{ width: group.share * 100 + '%' }" /></span>
                <span>{{ percent(group.share) }}</span>
              </div>
            </td>
            <td class="number">{{ group.count.toLocaleString(locale) }}</td>
          </tr>
          <template v-if="expanded.has(group.reason)">
            <tr v-for="item in group.models" :key="`${item.service}:${item.model}`" class="model">
              <td><span class="muted">{{ serviceName(item.service) }}</span>{{ modelName(item.model) }}</td>
              <td class="number">{{ item.tokens?.toLocaleString(locale) ?? '—' }}</td>
              <td class="number">{{ percent(share(item.tokens)) }}</td>
              <td class="number"><button class="text-link" @click="selected = item">{{ t('查看 {count} 条', { count: item.count.toLocaleString(locale) }) }}</button></td>
            </tr>
          </template>
        </tbody>
      </table>
    </div>
    <UsageDetailDialog v-if="detail" :title="detail.title" :group-key="detail.key" kind="model" :reason="detail.reason"
      :records="detail.records" :filter :state @close="selected = undefined" />
  </section>
</template>

<style scoped>
.unpriced { padding-bottom: 6px; }
.section-heading { flex-wrap: wrap; gap: 6px; margin-bottom: 10px; }
.table-scroll { border-top: 1px solid var(--border); max-height: 420px; }
th, td { padding: 8px; }
th:first-child, td:first-child { padding-left: 4px; }
.table-link { font-weight: 500; min-height: 22px; }
.table-link svg { margin-left: 0; color: inherit; }
.table-link[aria-expanded=true] svg { transform: rotate(90deg); }
.share { display: flex; align-items: center; justify-content: flex-end; }
.share > :last-child { min-width: 6ch; }
.track { width: 96px; height: 6px; margin-right: 12px; border-radius: 4px; overflow: hidden; background: color-mix(in srgb, var(--unpriced) 13%, transparent); }
.track i { display: block; height: 100%; background: var(--unpriced); border-radius: inherit; }
.model { background: color-mix(in srgb, var(--secondary) 55%, var(--card)); }
.model td:first-child { padding-left: 26px; overflow-wrap: anywhere; }
.model .muted { display: inline-block; width: 92px; }
tbody:last-child tr:last-child td { border-bottom: 0; }
@container overview (width < 800px) { .track { width: 54px; } }
</style>

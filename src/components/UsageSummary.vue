<script setup lang="ts">
import { computed, ref } from 'vue'
import { ChevronRight, Database, Wallet } from '@lucide/vue'
import { locale, t } from '@/lib/i18n'
import { costCardTitle, costParts, costTooltip, dateText, money, percent, summaryAmount, tokenParts, type Summary } from '@/lib/usage'
import type { SessionCosts, UsageSummary } from '@/types'
import SessionBreakdown from './SessionBreakdown.vue'
import AnimatedNumber from './AnimatedNumber.vue'
import UsageComparison from './UsageComparison.vue'

const props = defineProps<{
  total: Summary
  unpricedTokens: number
  previous: { from: number; to: number; total: UsageSummary } | null
  costs?: SessionCosts
  costError: boolean
}>()
const expanded = ref(false)
const coverage = computed(() => {
  const { tokens } = props.total
  if (!tokens) return '—'
  const ratio = (tokens - props.unpricedTokens) / tokens
  if (props.unpricedTokens && ratio >= 0.9995) return '<100%'
  if (ratio > 0 && ratio < 0.0005) return '<0.1%'
  return percent(ratio)
})
const tokens = computed(() => tokenParts(props.total))
const fees = computed(() => costParts(props.total, props.costs))
const cost = computed(() => summaryAmount(props.total))
const priorCost = computed(() => props.previous && summaryAmount(props.previous.total))
const priorText = computed(() => {
  if (!props.previous) return
  const { from, to, total } = props.previous
  const range = t('上期 {range}', { range: `${dateText(from)} — ${dateText(to)}` })
  const coverage = t('已计价 {priced}/{count} 条', { priced: total.priced, count: total.count })
  return `${range} · ${total.tokens.toLocaleString(locale.value)} Tokens · ${costTooltip(total)} · ${coverage}`
})
</script>

<template>
  <div class="usage-summary">
    <section class="surface token-panel">
      <header>
        <h2><Database />{{ t('Token 统计') }}</h2>
        <div v-if="previous" class="period-diff" :title="priorText">
          <span v-if="previous.total.tokens !== total.tokens">{{ t('较上期') }}</span>
          <UsageComparison kind="tokens" :current="total.tokens" :previous="previous.total.tokens" />
        </div>
      </header>
      <SessionBreakdown :total="total.tokens" :title="`${total.tokens.toLocaleString(locale)} Tokens`"
        :label="total.incomplete ? t('已知用量') : t('总用量')" :parts="tokens" />
      <footer>
        <span :title="t('缓存命中 ÷ 全部输入')">{{ t('缓存命中率') }} <strong><AnimatedNumber :value="total.hitRate" kind="rate" /></strong></span>
        <span>{{ t('对话数') }} <strong>{{ total.sessions.toLocaleString(locale) }}</strong></span>
        <span>{{ t('记录数') }} <strong>{{ total.count.toLocaleString(locale) }}</strong></span>
      </footer>
    </section>
    <section class="surface fee-panel">
      <header>
        <h2><Wallet />{{ t('估算费用') }}</h2>
        <div v-if="priorCost !== null && cost !== null" class="period-diff" :title="priorText">
          <span v-if="priorCost !== cost">{{ t('较上期') }}</span>
          <UsageComparison kind="money" :current="cost" :previous="priorCost" />
        </div>
      </header>
      <div class="fee-content">
        <strong :class="{ 'unpriced-text': cost === null }" :title="costTooltip(total)">
          <AnimatedNumber :value="cost" kind="money" :empty="t('未定价')" />
        </strong>
        <span v-if="costError" role="alert" class="unpriced-text">{{ t('分项费用读取失败') }}</span>
        <template v-else-if="costs">
          <div v-if="cost" class="fee-strip" aria-hidden="true">
            <i v-for="item in fees" :key="item.kind" :style="{ width: (item.share ?? 0) * 100 + '%', background: item.color }" />
          </div>
          <dl>
            <div v-for="item in fees" :key="item.kind">
              <dt><i :style="{ background: item.color }" />{{ item.label }}</dt>
              <dd>{{ item.value === null ? '—' : money(item.value) }}</dd>
              <dd>{{ percent(item.share) }}</dd>
            </div>
          </dl>
        </template>
      </div>
      <footer :title="costCardTitle(total)">
        <span>{{ t('API 等价估算') }}</span>
        <button v-if="total.unpriced" class="coverage unpriced-text" :aria-expanded="expanded" @click="expanded = !expanded">
          {{ t('Token 计价覆盖率') }} {{ coverage }} <ChevronRight :size="14" aria-hidden="true" />
        </button>
        <span v-else>{{ t('Token 计价覆盖率') }} {{ coverage }}</span>
      </footer>
    </section>
  </div>
  <slot v-if="expanded && total.unpriced" />
</template>

<style scoped>
.usage-summary { display: grid; gap: 12px; grid-template-columns: minmax(0, 1.05fr) minmax(0, 1fr); }
section { display: grid; grid-template-rows: auto 1fr auto; gap: 12px; padding: 14px 16px; }
header, footer, .period-diff, dt { display: flex; align-items: center; }
header, footer { justify-content: space-between; flex-wrap: wrap; gap: 3px 10px; }
.period-diff { gap: 5px; white-space: nowrap; color: var(--muted); font-size: 11px; margin-left: auto; }
.period-diff :deep(.summary-change) { font-weight: 500; }
.token-panel :deep(.breakdown) { grid-template-columns: 124px minmax(0, 1fr); gap: 20px; padding-block: 1px; }
.token-panel :deep(.breakdown-ring) { width: 122px; height: 122px; padding: 13px; }
.token-panel :deep(.breakdown-ring strong) { font-size: 19px; letter-spacing: -.35px; }
.token-panel :deep(.breakdown-ring strong + span) { font-size: 11px; }
.token-panel :deep(dl) { gap: 17px 24px; }
.token-panel :deep(dl > div) { row-gap: 3px; font-size: 12px; }
.token-panel :deep(dt) { font-weight: 500; gap: 6px; }
.token-panel :deep(dd:last-child) { color: var(--foreground); font-size: 15px; font-weight: 600; padding-left: 15px; line-height: 20px; overflow-wrap: anywhere; }
.token-panel :deep(dd:nth-child(2)) { color: var(--muted); font-weight: 400; font-size: 11px; }
.usage-summary :deep(dt i) { width: 9px; height: 9px; border-radius: 2px; flex: none; }
footer { border-top: 1px solid var(--border); padding-top: 10px; color: var(--muted); font-size: 12px; line-height: 19px; }
.coverage { display: inline-flex; align-items: center; gap: 4px; font-variant-numeric: tabular-nums; }
.coverage:hover { text-decoration: underline; }
.coverage[aria-expanded=true] svg { transform: rotate(90deg); }
footer strong { color: var(--foreground); margin-left: 4px; font-size: 13px; }
.token-panel footer { column-gap: 18px; }
.token-panel footer > :first-child { margin-right: auto; }
.fee-content { display: grid; align-content: center; gap: 10px; font-size: 12px; }
.fee-content > strong { font-size: 27px; line-height: 1.1; letter-spacing: -.5px; }
.fee-strip { display: flex; height: 14px; border-radius: 4px; overflow: hidden; }
.fee-content dl { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 9px 24px; }
.fee-content dl > div { display: grid; grid-template-columns: 1fr auto 5.5ch; align-items: center; gap: 6px; }
dt { gap: 6px; }
dd { text-align: right; font-weight: 550; }
dd:last-child { font-size: 11px; color: var(--muted); font-weight: 400; }
:lang(en) .token-panel footer { column-gap: 8px; }
:lang(en) .token-panel :deep(dl), :lang(en) .fee-content dl { column-gap: 14px; }
:lang(en) .token-panel :deep(dt), :lang(en) .fee-content dl > div { font-size: 11px; gap: 4px; }
@container overview (width < 860px) {
  .token-panel :deep(.breakdown) { grid-template-columns: 110px minmax(0, 1fr); gap: 14px; }
  .token-panel :deep(.breakdown-ring) { width: 106px; height: 106px; padding: 11px; }
  .token-panel :deep(dl), .fee-content dl { column-gap: 14px; }
}
@container overview (width < 800px) {
  .usage-summary { grid-template-columns: minmax(0, 1fr); gap: 10px; }
  section { gap: 8px; padding: 12px 14px; }
  .token-panel :deep(.breakdown) { grid-template-columns: 124px minmax(0, 1fr); gap: 30px; }
  .token-panel :deep(dl), .fee-content dl { column-gap: 36px; }
  footer { padding-top: 7px; }
  .fee-content { gap: 8px; }
  .fee-content > strong { font-size: 24px; }
  .fee-strip { height: 12px; }
}
</style>

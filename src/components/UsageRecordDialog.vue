<script setup lang="ts">
import { privateProject, privateSession } from '@/lib/privacy'
import { locale, t, backendText } from '@/lib/i18n'
import { computed, onMounted, ref, useTemplateRef } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import type { AppSnapshot, CostBreakdown, UsageRecord } from '@/types'
import { isPreview } from '@/lib/app'
import { previewCostBreakdown } from '@/lib/preview'
import { basename, billingTierLabel, dateText, exactMoney, modelName, reportedTokenCount, serviceName, tokenCount } from '@/lib/usage'
import { Button } from '@/components/ui/button'
import PricingDialog from './PricingDialog.vue'
import AppDialogContent from './AppDialogContent.vue'
import { Dialog, DialogHeader, DialogTitle, DialogDescription } from '@/components/ui/dialog'

const props = defineProps<{ record: UsageRecord; state: AppSnapshot }>()
const emit = defineEmits<{ close: []; restoreFocus: [] }>()
const detail = ref<CostBreakdown | null>(null)
const pricingOpen = ref(false)
const recordActions = useTemplateRef<HTMLElement>('recordActions')
const pricingTarget = ref<{ service: string; model: string }>()
const reasons = {
  unknownModel: '日志未报告模型',
  missingTokens: '日志缺少所需 Token 数',
  unknownCacheDuration: '缓存写入时长未报告',
  unsupportedTier: '计费档位不受支持',
  missingRates: '缺少所需单价',
  missingLongContextRates: '缺少长上下文单价',
  missingMultiplier: '缺少档位倍率',
} as const
const editable = computed(() => ['missingRates', 'missingLongContextRates', 'missingMultiplier'].includes(detail.value?.unpricedReason ?? ''))
function openPricing() {
  pricingTarget.value = { service: props.record.service, model: detail.value?.pricingModel ?? props.record.model }
  pricingOpen.value = true
}
const loading = ref(false)
const error = ref<string | null>(null)
const title = computed(() => (props.record.service === 'codex' ? props.state.usage.sessionTitles[props.record.session] : undefined) || basename(props.state.usage.projectRoots[props.record.project] ?? props.record.project))
const labels = computed(() => ({ input: t('新增输入'), output: t('输出'), cached: t('缓存命中'), cacheWrite: t('缓存写入'), cacheWriteLong: t('长时缓存写入') }))
const components = computed(() => detail.value?.components.filter(component => component.kind !== 'cacheWriteLong' || component.tokens > 0) ?? [])
async function load() {
  loading.value = true
  error.value = null
  if (isPreview) detail.value = previewCostBreakdown(props.record)
  else await invoke<CostBreakdown>('usage_cost_detail', { recordId: props.record.id }).then(value => { detail.value = value }, reason => { error.value = String(reason) })
  loading.value = false
}
onMounted(load)
</script>

<template>
  <Dialog :open="true" @update:open="value => { if (!value) emit('close') }"><AppDialogContent class="cost-dialog" @close-auto-focus.prevent="emit('restoreFocus')"><DialogHeader><DialogTitle>{{ t('用量记录') }}</DialogTitle><DialogDescription>{{ dateText(record.date, true) }} · {{ serviceName(record.service) }} · {{ modelName(record.model) }}</DialogDescription></DialogHeader>
    <div class="record-cost-body">
      <dl class="record-identity">
        <div><dt>{{ t('对话') }}</dt><dd>{{ state.settings.privacyMode ? privateSession(record.service, record.session) : title }}</dd></div>
        <div v-if="!state.settings.privacyMode"><dt>{{ t('会话 ID') }}</dt><dd><code>{{ record.session }}</code></dd></div>
        <div><dt>{{ t('项目') }}</dt><dd><code>{{ state.settings.privacyMode ? privateProject(record, state.usage.projectRoots) : record.project || t('未知项目') }}</code></dd></div>
        <div v-if="record.service === 'codex'"><dt>{{ t('思考强度') }}</dt><dd>{{ record.reasoningEffort ?? '—' }}</dd></div>
      </dl>
      <div class="record-billing"><span>{{ record.service === 'antigravity' ? t('按模型单价') : billingTierLabel(record) }}</span><span>{{ tokenCount(record).toLocaleString(locale) }} Tokens</span><template v-if="detail"><span>{{ t('倍率 {multiplier}', { multiplier: detail.multiplier === null ? t('未知') : `×${detail.multiplier}` }) }}</span><span v-if="detail.longContext">{{ t('长上下文 · 输入超过 {count} Tokens', { count: detail.contextThreshold?.toLocaleString(locale) ?? '—' }) }}</span></template></div>
      <div v-if="loading" class="empty-state" role="status">{{ t('正在读取费用明细…') }}</div>
      <div v-else-if="error" class="notice warning" role="alert">{{ backendText(error) }}<Button variant="outline" size="sm" @click="load">{{ t('重试') }}</Button></div>
      <template v-else-if="detail">
        <div class="table-scroll"><table class="cost-breakdown"><thead><tr><th>{{ t('用量') }}</th><th class="number">Tokens</th><th class="number">{{ t('单价 / 百万 Tokens') }}</th><th class="number">{{ t('费用') }}</th></tr></thead><tbody><tr v-for="component in components" :key="component.kind"><td>{{ labels[component.kind] }}</td><td class="number">{{ reportedTokenCount(record, component.kind) === null ? t('未报告') : component.tokens.toLocaleString(locale) }}</td><td class="number">{{ component.rate === null ? t('未知') : exactMoney(component.rate) }}</td><td class="number" :class="{ 'unpriced-text': component.amount === null }">{{ reportedTokenCount(record, component.kind) === null ? '—' : exactMoney(component.amount) }}</td></tr></tbody><tfoot><tr><th colspan="3">{{ t('合计') }}<span class="muted"> · {{ t('API 等价估算') }}</span></th><td class="number" :class="{ 'unpriced-text': detail.total === null }"><strong>{{ exactMoney(detail.total) }}</strong></td></tr></tfoot></table></div>
        <p v-if="detail.pricingModel" class="muted pricing-model">{{ t('计价模型 · {model}', { model: modelName(detail.pricingModel) }) }}</p>
        <p v-if="detail.unpricedReason" class="unpriced-text">{{ t(reasons[detail.unpricedReason]) }}</p>
      </template>
    </div>
    <div ref="recordActions" class="dialog-actions"><Button v-if="editable" variant="outline" @click="openPricing">{{ t('编辑模型定价…') }}</Button><Button @click="emit('close')">{{ t('完成') }}</Button></div>
    <PricingDialog v-if="pricingTarget" v-model:open="pricingOpen" :state="state" :target="pricingTarget" @saved="load" @restore-focus="recordActions?.querySelector<HTMLButtonElement>(loading ? 'button:last-child' : 'button')?.focus()" />
  </AppDialogContent></Dialog>
</template>

<style scoped>
.record-cost-body { overflow: auto; min-height: 0; display: grid; gap: 16px; font-size: 12px; }
.record-identity { display: grid; gap: 10px; margin: 0; }
.record-identity > div { display: grid; grid-template-columns: 64px minmax(0, 1fr); gap: 12px; }
dt, .record-billing, .pricing-model { color: var(--muted); }
dd { margin: 0; overflow-wrap: anywhere; user-select: text; }
code { font-size: 11px; }
.record-billing { display: flex; gap: 8px 18px; flex-wrap: wrap; font-variant-numeric: tabular-nums; }
.cost-breakdown { min-width: 560px; }
.cost-breakdown tfoot th { position: static; font-weight: 500; }
.cost-breakdown tfoot td { border-bottom: 1px solid var(--border); }
.cost-breakdown tfoot span { font-weight: 400; font-size: 11px; }
</style>

<script setup lang="ts">
import { computed } from 'vue'
import { quotaRefreshStatus, t } from '@/lib/i18n'
import { RefreshCw } from '@lucide/vue'
import type { AppSnapshot } from '@/types'
import { execute } from '@/lib/app'
import { dateText, visibleBucket } from '@/lib/usage'
import { Button } from '@/components/ui/button'
import DeadlineCountdown from './DeadlineCountdown.vue'
import AnimatedNumber from './AnimatedNumber.vue'
import antigravityIcon from '@/assets/antigravity.svg?url'

const props = defineProps<{ state: AppSnapshot; now: number }>()
const refresh = computed(() => quotaRefreshStatus(props.state.antigravity, props.now))
const groups = computed(() => props.state.antigravity.groups.map(group => ({
  ...group, buckets: group.buckets.map(bucket => visibleBucket(bucket, props.now)),
})))
const sourceNames = { ide: 'IDE', desktop: 'App', cli: 'CLI' } as const
const timeLabels = { ide: '上次观察到变化', desktop: '上次读取面板', cli: '上次读取' } as const
const tone = (remaining: number | null) => remaining === null ? 'unknown' : remaining <= 0 ? 'exhausted' : remaining <= 20 ? 'warning' : 'normal'
</script>

<template>
  <section class="surface antigravity-surface" aria-labelledby="antigravity-heading">
    <div class="section-heading">
      <div class="service-title-group">
        <img class="service-icon" :src="antigravityIcon" alt="" />
        <h2 id="antigravity-heading">Antigravity</h2>
        <span class="brand-meta-tag">{{ sourceNames[state.settings.antigravitySource] }}</span>
      </div>
      <div class="setting-actions">
        <span v-if="state.antigravity.lastSuccess !== null" class="muted">{{ t(timeLabels[state.settings.antigravitySource]) }} · {{ dateText(state.antigravity.lastSuccess, true) }}</span>
        <Button variant="outline" size="sm" :disabled="!state.settings.antigravityEnabled || state.antigravity.refreshing || refresh.limited" @click="execute('refresh_antigravity')">
          <RefreshCw :size="14" :class="{ spinning: state.antigravity.refreshing }" />{{ state.antigravity.refreshing ? t('读取中…') : t('刷新') }}
        </Button>
      </div>
    </div>
    <p v-if="!state.settings.antigravityEnabled" class="notice">{{ t('Antigravity 监测已关闭，可在设置中开启。') }}</p>
    <p v-if="refresh.message" class="notice warning" role="status">{{ refresh.message }}<span v-if="state.antigravity.groups.length"> {{ t('上次读数已过期。') }}</span></p>
    <div v-if="!state.antigravity.groups.length && !refresh.message && state.settings.antigravityEnabled" class="empty-state">{{ state.antigravity.refreshing ? t('正在读取 Antigravity 额度…') : t('暂无额度数据') }}</div>
    <div v-if="state.antigravity.groups.length" class="table-scroll">
      <table aria-labelledby="antigravity-heading">
        <thead><tr>
          <th>{{ state.settings.antigravitySource === 'ide' ? t('模型') : t('模型分组') }}</th>
          <th>{{ t('窗口') }}</th>
          <th>{{ t('剩余') }}</th>
          <th class="number">{{ t('倒计时') }}</th>
          <th class="number">{{ t('重置时间') }}</th>
        </tr></thead>
        <tbody v-for="(group, index) in groups" :key="index">
          <tr v-for="(bucket, row) in group.buckets" :key="bucket.id" :class="tone(bucket.remainingPercent)" :title="bucket.name + ' · ' + t('额度桶：{id}', { id: bucket.id })">
            <th v-if="state.settings.antigravitySource === 'ide'" scope="row">{{ bucket.name }}</th>
            <th v-else-if="row === 0" scope="rowgroup" :rowspan="group.buckets.length">{{ group.name }}</th>
            <td>{{ bucket.window === '5h' ? '5h' : bucket.window === 'weekly' ? '7d' : t('额度') }}</td>
            <td>
              <div class="remaining">
                <div v-if="bucket.remainingPercent !== null" class="meter" aria-hidden="true">
                  <span v-for="n in 5" :key="n"><i :style="{ width: Math.min(100, Math.max(0, bucket.remainingPercent * 5 - (n - 1) * 100)) + '%' }" /></span>
                </div>
                <strong><AnimatedNumber :value="bucket.remainingPercent === null ? null : Math.floor(bucket.remainingPercent)" :empty="bucket.empty" suffix="%" /></strong>
              </div>
            </td>
            <td class="number"><DeadlineCountdown v-if="bucket.resetsAt !== null" :resets-at="bucket.resetsAt" :now /><template v-else>—</template></td>
            <td class="number">{{ bucket.resetsAt !== null ? dateText(bucket.resetsAt) : bucket.disabled ? '—' : t('未知') }}</td>
          </tr>
        </tbody>
      </table>
    </div>
  </section>
</template>

<style scoped>
table { table-layout: fixed; min-width: 565px; }
th, td { padding: 6px 4px; height: 32px; border: 0; color: var(--muted); }
th { position: static; background: transparent; }
thead th:first-child { width: 23%; }
thead th:nth-child(2) { width: 64px; }
thead th:nth-child(4) { width: 17%; }
thead th:last-child { width: 136px; }
tbody { border-top: 1px solid var(--border); }
tbody th { color: var(--foreground); vertical-align: top; overflow-wrap: anywhere; }
tbody tr:is(:nth-child(even), :hover) { background: transparent; }
tbody:has([scope="rowgroup"]):hover, tbody tr:has([scope="row"]):hover { background: color-mix(in srgb, var(--accent) 50%, transparent); }
tr { --quota-color: var(--quota-normal); }
.warning { --quota-color: var(--quota-warning); }
.exhausted { --quota-color: var(--quota-exhausted); }
.unknown { --quota-color: var(--muted); }
.remaining { display: flex; gap: 10px; align-items: center; justify-content: flex-end; }
.remaining strong { text-align: right; min-width: 48px; color: var(--quota-color); font-size: 14px; }
.meter { display: flex; flex: 1; gap: 3px; }
.meter span { flex: 1; height: 10px; border-radius: 2px; overflow: hidden; background: var(--secondary); }
.meter i { display: block; height: 100%; background: var(--quota-color); }
@media (prefers-reduced-motion: no-preference) {
  :root:not(.no-animation) .meter i { transition: width .24s ease-out; }
}
</style>

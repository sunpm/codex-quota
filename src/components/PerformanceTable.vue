<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { ChevronRight } from '@lucide/vue'
import { t, locale } from '@/lib/i18n'
import { modelName } from '@/lib/usage'
import { compareTableNumbers, useTablePagination } from '@/lib/table'
import { afterFirst, performanceSort as sort, performanceDirection as direction } from '@/lib/usage-filters'
import type { ModelPerformance } from '@/lib/usage-performance'
import TableHeaderHelp from './TableHeaderHelp.vue'
import TableSortButton from './TableSortButton.vue'
import TablePagination from './TablePagination.vue'
import antigravityIcon from '@/assets/antigravity.svg?url'

const props = defineProps<{ rows: ModelPerformance[]; resetKey: string }>()
defineEmits<{ open: [model: ModelPerformance, slow?: boolean] }>()
const columns = [
  { key: 'speed', label: '速度中位数', help: 'medianSpeed' },
  { key: 'median', label: '首字中位数', help: 'median' },
  { key: 'p95', label: '首字 P95', help: 'p95' },
  { key: 'samples', label: '测速样本' },
  { key: 'slowFirst', label: '慢首字' },
] as const
type Sort = typeof columns[number]['key']

const tableScroll = ref<HTMLElement>()
const maximum = computed(() => Math.max(...props.rows.map(row => row.speed ?? 0)))
const sorted = computed(() => [...props.rows].sort((a, b) =>
  compareTableNumbers(a[sort.value], b[sort.value], direction.value) || a.model.localeCompare(b.model)))
const { page, pageSize, pageRows } = useTablePagination(sorted, 'usage.summary.pageSize.v1')
watch([sort, direction, () => props.resetKey], () => { page.value = 1 })
watch([page, pageSize, sort, direction, () => props.resetKey], () => tableScroll.value?.scrollTo(0, 0))
function select(key: Sort) {
  direction.value = sort.value === key && direction.value === 'desc' ? 'asc' : 'desc'
  sort.value = key
}
</script>

<template>
  <div ref="tableScroll" class="table-scroll">
    <table class="performance-table">
      <thead><tr>
        <th>{{ t('模型') }}</th>
        <th v-for="col in columns" :key="col.key" class="number" :aria-sort="sort !== col.key ? 'none' : direction === 'asc' ? 'ascending' : 'descending'">
          <TableHeaderHelp v-if="'help' in col" :metric="col.help" :after-first>
            <TableSortButton title="" :label="t(col.label)" :active="sort === col.key" :direction @click="select(col.key)" />
          </TableHeaderHelp>
          <TableSortButton v-else :label="t(col.label)" :active="sort === col.key" :direction @click="select(col.key)" />
        </th>
      </tr></thead>
      <tbody><tr v-for="row in pageRows" :key="row.service + ':' + row.model" @click="$emit('open', row)">
        <td>
          <button class="table-link" :title="modelName(row.model)" @click.stop="$emit('open', row)">
            <span v-if="row.service === 'codex'" class="service-icon codex-icon" aria-label="Codex" />
            <img v-else class="service-icon" :src="antigravityIcon" alt="Antigravity" />
            <span>{{ modelName(row.model) }}</span><ChevronRight :size="13" />
          </button>
        </td>
        <td class="number">
          <div v-if="row.speed !== null" class="speed">
            <span class="track" aria-hidden="true"><span :style="{ width: (row.speed / maximum * 100) + '%' }" /></span>
            {{ row.speed.toFixed(1) }} t/s
          </div>
          <template v-else>—</template>
        </td>
        <td v-for="key in (['median', 'p95'] as const)" :key class="number" :title="t('有效首字计时 {count} 条', { count: row.firstSamples.toLocaleString(locale) })">
          {{ row[key] === null ? '—' : '≈' + row[key].toFixed(2) + 's' }}
        </td>
        <td class="number">{{ afterFirst && row.service === 'antigravity' ? '—' : row.samples.toLocaleString(locale) }}</td>
        <td class="number">
          <button v-if="row.slowFirst" class="text-link inline-flex items-center" @click.stop="$emit('open', row, true)">
            {{ t('{count} 条', { count: row.slowFirst.toLocaleString(locale) }) }}<ChevronRight :size="13" />
          </button>
          <template v-else>{{ row.firstSamples ? 0 : '—' }}</template>
        </td>
      </tr></tbody>
    </table>
  </div>
  <TablePagination v-model:page="page" v-model:page-size="pageSize" :total="rows.length" />
</template>
<style scoped>
.performance-table th.number { width: 13%; }
.performance-table th:nth-child(2) { width: 22%; }
.table-link { min-width: 125px; max-width: 28cqw; }
.speed { display: grid; grid-template-columns: minmax(35px, 100px) 65px; align-items: center; justify-content: end; gap: 8px; }
.track { background: var(--secondary); border-radius: 4px; }
.track span { display: block; height: 6px; background: var(--primary); border-radius: inherit; }
</style>

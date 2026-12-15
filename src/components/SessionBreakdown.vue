<script setup lang="ts">
import { computed } from 'vue'
import { percent } from '@/lib/usage'
import AnimatedNumber from './AnimatedNumber.vue'

const props = defineProps<{
  total: number
  label: string
  parts: { label: string; color: string; value: number | null; text: string }[]
}>()

const fill = computed(() => {
  if (!props.total) return 'var(--secondary)'
  let end = 0
  const stops = []
  for (const part of props.parts) {
    if (!part.value) continue
    const start = end
    end += part.value / props.total * 100
    stops.push(`${part.color} ${start}% ${end}%`)
  }
  return `conic-gradient(${stops.join(', ')})`
})
</script>

<template>
  <div class="breakdown">
    <div class="breakdown-ring" :style="{ background: fill }">
      <div>
        <strong><slot><AnimatedNumber :value="total" kind="tokens" /></slot></strong>
        <span>{{ label }}</span>
      </div>
    </div>
    <dl>
      <div v-for="part in parts" :key="part.label">
        <dt><i :style="{ background: part.color }" />{{ part.label }}</dt>
        <dd>{{ percent(total && part.value !== null ? part.value / total : null) }}</dd>
        <dd>{{ part.text }}</dd>
      </div>
    </dl>
  </div>
</template>

<style scoped>
.breakdown { display: grid; grid-template-columns: 112px 1fr; gap: 24px; align-items: center; }
.breakdown-ring { justify-self: center; display: grid; width: 100px; height: 100px; padding: 11px; border-radius: 50%; }
.breakdown-ring > div { display: grid; place-content: center; text-align: center; background: var(--card); border-radius: 50%; }
.breakdown-ring strong { font-size: 15px; line-height: 1.45; }
.breakdown-ring strong + span, dd:last-child { font-size: 12px; color: var(--muted); font-weight: 400; }
dl { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 14px 32px; }
dl > div { display: grid; grid-template-columns: 1fr auto; align-items: center; row-gap: 2px; font-weight: 600; }
dt { display: flex; align-items: center; gap: 8px; }
i { width: 10px; height: 10px; border-radius: 2px; }
dd:last-child { grid-column: 1/-1; padding-left: 18px; }
</style>

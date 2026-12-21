<script setup lang="ts">
import { locale } from '@/lib/i18n'
import { computed, inject, type Ref } from 'vue'
import NumberFlow from '@number-flow/vue'
import { numberOptions, type NumberStyle } from '@/lib/number-format'

const props = withDefaults(defineProps<{
  value: number | null
  kind?: NumberStyle
  suffix?: string
  empty?: string
}>(), { kind: 'number', empty: '—' })
const animate = inject<Ref<boolean>>('numberAnimations')
const format = computed(() => numberOptions(props.kind, props.value ?? 0))
const timing = { duration: 240, easing: 'ease-out' }
const spinTiming = { duration: 400, easing: 'ease-out' }
</script>

<template>
  <span v-if="value === null">{{ empty }}</span>
  <NumberFlow v-else-if="animate" :value :format :locales="locale" :suffix
    :spin-timing="spinTiming" :transform-timing="timing" :opacity-timing="timing" />
  <span v-else>{{ value.toLocaleString(locale, format) }}{{ suffix }}</span>
</template>

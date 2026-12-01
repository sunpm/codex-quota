<script setup lang="ts">
import { t } from '@/lib/i18n'
import { ArrowDown, ArrowUp, ArrowDownUp } from '@lucide/vue'
import type { SortDirection } from '@/lib/table'

defineProps<{ label: string; active: boolean; direction: SortDirection }>()
defineEmits<{ click: [] }>()
</script>

<template>
  <button class="table-sort" :title="label" :aria-label="t(active && direction === 'desc' ? '按{label}升序排序' : '按{label}降序排序', { label })" @click="$emit('click')"><span>{{ label }}</span><component :is="active ? direction === 'asc' ? ArrowUp : ArrowDown : ArrowDownUp" :size="11" /></button>
</template>

<script setup lang="ts">
import { t } from '@/lib/i18n'
import { serviceName } from '@/lib/usage'
import type { ServiceFilter } from '@/types'
import antigravityIcon from '@/assets/antigravity.svg?url'
import SlidingSelection from './SlidingSelection.vue'

const selected = defineModel<ServiceFilter>({ required: true })
const services = ['codex', 'antigravity'] as const
</script>

<template>
  <SlidingSelection v-slot="{ highlight }" :selection="selected" class="segmented service-filter" role="radiogroup" :aria-label="t('服务筛选')">
    <component :is="highlight ? 'span' : 'label'" class="segment-option" :data-selected="selected === 'all'">
      <input v-if="!highlight" v-model="selected" class="sr-only" type="radio" name="service-filter" value="all" :aria-label="t('全部服务')" />{{ t('全部') }}
    </component>
    <component :is="highlight ? 'span' : 'label'" v-for="service in services" :key="service" class="segment-option service-option" :data-selected="selected === service" :title="serviceName(service)">
      <input v-if="!highlight" v-model="selected" class="sr-only" type="radio" name="service-filter" :value="service" :aria-label="serviceName(service)" />
      <span v-if="service === 'codex'" class="service-icon codex-icon" aria-hidden="true" />
      <img v-else class="service-icon" :src="antigravityIcon" alt="" />
      <span class="service-word">{{ serviceName(service) }}</span>
    </component>
  </SlidingSelection>
</template>

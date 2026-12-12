<script setup lang="ts">
import { CircleHelp } from '@lucide/vue'
import { TooltipContent, TooltipPortal, TooltipProvider, TooltipRoot, TooltipTrigger } from 'reka-ui'
import { Button } from '@/components/ui/button'
import { t, type Message } from '@/lib/i18n'

const props = defineProps<{ for?: string; id?: string; label: Message; help: Message }>()
</script>

<template>
  <span class="inline-flex items-center gap-0.5">
    <label v-if="props.for" :for="props.for">{{ t(label) }}</label>
    <span v-else :id>{{ t(label) }}</span>
    <TooltipProvider :delay-duration="200">
      <TooltipRoot>
        <TooltipTrigger as-child>
          <Button as="span" role="img" tabindex="0" variant="ghost" size="icon-xs"
            class="source-info-trigger size-5 rounded-sm text-muted-foreground transition-colors"
            :aria-label="t('{setting}说明', { setting: t(label) })">
            <CircleHelp class="size-3.5" aria-hidden="true" />
          </Button>
        </TooltipTrigger>
        <TooltipPortal>
          <TooltipContent class="source-info-tooltip shadow-md" side="top" align="start" :side-offset="6" :collision-padding="8">
            {{ t(help) }}
          </TooltipContent>
        </TooltipPortal>
      </TooltipRoot>
    </TooltipProvider>
  </span>
</template>

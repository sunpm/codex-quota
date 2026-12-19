<script setup lang="ts">
import { ref, shallowRef } from 'vue'
import { useTimeoutFn } from '@vueuse/core'
import { TooltipContent, TooltipPortal, TooltipProvider, TooltipRoot, TooltipTrigger, type TooltipTriggerProps } from 'reka-ui'

const props = defineProps<{ followPointer?: boolean; disabled?: boolean }>()
const label = ref('')
const reference = shallowRef<TooltipTriggerProps['reference']>()
let pointerBounds = new DOMRect()
const pointer = { getBoundingClientRect: () => pointerBounds }

// 只在格间留出短暂的移入时间，避免连续扫过时闪烁。
const { start: delayClose, stop: cancelClose } = useTimeoutFn(() => { label.value = '' }, 60, { immediate: false })

function inspect(event: PointerEvent | FocusEvent) {
  const cell = (event.target as Element).closest('[tabindex]')
  if (!cell) return delayClose()
  cancelClose()
  label.value = cell.getAttribute('aria-label') ?? ''
  if (props.followPointer && event instanceof PointerEvent) {
    pointerBounds = new DOMRect(event.clientX, event.clientY)
    reference.value = pointer
  } else {
    reference.value = cell
  }
}
</script>

<template>
  <TooltipProvider :delay-duration="0">
    <TooltipRoot :open="!disabled && !!label" disable-hoverable-content @update:open="!$event && (label = '')">
      <TooltipTrigger as-child :reference @pointermove="inspect" @focusin="inspect" @focusout="label = ''">
        <slot />
      </TooltipTrigger>
      <TooltipPortal>
        <div class="pointer-events-none">
          <TooltipContent class="source-info-tooltip activity-tooltip shadow-md tabular-nums" :aria-label="label" side="top"
            :side-offset="8" :collision-padding="8" :update-position-strategy="reference === pointer ? 'always' : 'optimized'">
            {{ label }}
          </TooltipContent>
        </div>
      </TooltipPortal>
    </TooltipRoot>
  </TooltipProvider>
</template>

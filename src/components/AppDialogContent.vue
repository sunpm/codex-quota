<script setup lang="ts">
import type { HTMLAttributes } from 'vue'
import { X } from '@lucide/vue'
import { useForwardPropsEmits, type DialogContentEmits, type DialogContentProps } from 'reka-ui'
import { DialogClose, DialogContent } from '@/components/ui/dialog'
import { t } from '@/lib/i18n'

defineOptions({ inheritAttrs: false })
const props = withDefaults(defineProps<DialogContentProps & {
  class?: HTMLAttributes['class']
  showCloseButton?: boolean
}>(), { showCloseButton: true })
const emit = defineEmits<DialogContentEmits>()
const forwarded = useForwardPropsEmits(props, emit)
</script>

<template>
  <DialogContent v-bind="{ ...$attrs, ...forwarded }" :show-close-button="false">
    <slot />
    <DialogClose v-if="showCloseButton" class="absolute opacity-70 transition-opacity" :aria-label="t('关闭')">
      <X :size="16" aria-hidden="true" />
    </DialogClose>
  </DialogContent>
</template>

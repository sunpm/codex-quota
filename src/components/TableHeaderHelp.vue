<script lang="ts">
import { computed, onBeforeUnmount, ref, useId } from 'vue'

const titles = { speed: '速度怎么算', firstToken: '首字时间', hitRate: '缓存命中率怎么算' } as const
const active = ref<{ id: string; pinned: boolean }>()
</script>

<script setup lang="ts">
import { t } from '@/lib/i18n'
import { useTimeoutFn } from '@vueuse/core'
import { CircleHelp } from '@lucide/vue'
import { TooltipContent, TooltipPortal, TooltipProvider, TooltipRoot, TooltipTrigger } from 'reka-ui'
import { Button } from '@/components/ui/button'

const props = defineProps<{ metric: keyof typeof titles }>()
const title = computed(() => t(titles[props.metric]))
const id = useId()
const open = computed(() => active.value?.id === id)
const pinned = computed(() => open.value && active.value?.pinned === true)
const { start: delayClose, stop: cancelClose } = useTimeoutFn(close, 200, { immediate: false })

function close() {
  cancelClose()
  if (open.value) active.value = undefined
}
onBeforeUnmount(close)

function preview(show: boolean) {
  if (active.value?.pinned) return
  if (!show) return delayClose()
  cancelClose()
  active.value = { id, pinned: false }
}

function togglePin() {
  cancelClose()
  active.value = pinned.value ? undefined : { id, pinned: true }
}
</script>

<template>
  <TooltipProvider :delay-duration="300" :skip-delay-duration="0">
    <TooltipRoot :open disable-closing-trigger disable-hoverable-content @update:open="preview">
      <TooltipTrigger as-child>
        <div class="table-help flex items-center gap-0.5" @pointerenter="cancelClose"
          @focusin="($event.target as HTMLElement).matches(':focus-visible') && preview(true)"
          @focusout="preview(false)" @click="close">
          <slot />
          <Button type="button" variant="ghost" size="icon-xs" class="size-5 rounded-sm aria-pressed:text-primary"
            :aria-label="title" :aria-pressed="pinned" :aria-describedby="open ? id : undefined" @click.stop="togglePin">
            <CircleHelp class="size-3.5" aria-hidden="true" />
          </Button>
        </div>
      </TooltipTrigger>
      <TooltipPortal>
        <TooltipContent class="source-info-tooltip shadow-md" side="top" :side-offset="6" :collision-padding="8"
          @pointerenter="cancelClose" @pointerleave="preview(false)"
          @escape-key-down="close" @pointer-down-outside="!$event.defaultPrevented && close()">
          <strong class="mb-0.5 block">{{ title }}</strong>
          <div :id>
            <template v-if="metric === 'speed'">
              <div>{{ t('输出 Tokens ÷（总耗时 − 首字等待时间）') }}</div>
              <div>{{ t('无输出、计时不全或生成不足 1 秒时显示 —') }}</div>
            </template>
            <template v-else-if="metric === 'firstToken'">{{ t('从发出请求到开始输出的等待时间。Codex 的首次输出可能是思考内容。') }}</template>
            <template v-else>{{ t('缓存命中 ÷（新增输入 + 缓存命中 + 缓存写入）') }}</template>
          </div>
        </TooltipContent>
      </TooltipPortal>
    </TooltipRoot>
  </TooltipProvider>
</template>

<script lang="ts">
import type { TooltipComponentOption } from 'echarts/components'

export const chartTooltip = {
  renderMode: 'html', transitionDuration: 0, hideDelay: 0,
  backgroundColor: 'var(--popover)', borderColor: 'var(--border)', borderRadius: 6, padding: [6, 10],
  textStyle: { color: 'var(--foreground)', fontSize: 12, fontWeight: 400 },
  extraCssText: 'font-family:inherit;font-variant-numeric:tabular-nums;box-shadow:var(--shadow-md)',
} satisfies TooltipComponentOption
</script>

<script setup lang="ts">
import { onBeforeUnmount, onMounted, watch, useTemplateRef } from 'vue'
import { locale } from '@/lib/i18n'
import { init, use, type EChartsCoreOption } from 'echarts/core'
import { BarChart, CustomChart, LineChart } from 'echarts/charts'
import { GridComponent, TooltipComponent, MarkAreaComponent, MarkLineComponent, VisualMapComponent, AriaComponent } from 'echarts/components'
import { CanvasRenderer } from 'echarts/renderers'
import type { ECElementEvent, EChartsType } from 'echarts/core'
import type { ChartTimeHover } from '@/types'

use([BarChart, CustomChart, LineChart, GridComponent, TooltipComponent, MarkAreaComponent, MarkLineComponent, VisualMapComponent, AriaComponent, CanvasRenderer])
const props = defineProps<{ option: EChartsCoreOption; label: string; height?: number; animations?: boolean; timeHover?: boolean; itemCount?: number }>()
const emit = defineEmits<{ timeHover: [value: ChartTimeHover | null]; timeSelect: [timestamp: number]; select: [dataIndex: number] }>()
const element = useTemplateRef('chartElement')
let chart: EChartsType | undefined
let cursor = 0
function inspect(event: KeyboardEvent) {
  if (!props.itemCount) return
  const last = props.itemCount - 1
  if (event.key === 'Enter') { emit('select', cursor); return }
  if (event.key === 'Home') cursor = 0
  else if (event.key === 'End') cursor = last
  else if (event.key === 'ArrowLeft') cursor = Math.max(0, cursor - 1)
  else if (event.key === 'ArrowRight') cursor = Math.min(last, cursor + 1)
  else return
  event.preventDefault()
  chart?.dispatchAction({ type: 'showTip', seriesIndex: 0, dataIndex: cursor })
}
let observer: ResizeObserver | undefined
const theme = window.matchMedia('(prefers-color-scheme: dark)')
const reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)')
function render() {
  if (!chart || !element.value) return
  cursor = 0
  if (props.timeHover) emit('timeHover', null)
  const styles = getComputedStyle(element.value)
  chart.setOption({
    backgroundColor: 'transparent',
    animation: props.animations !== false && !reducedMotion.matches,
    animationDuration: 220,
    textStyle: { fontFamily: 'system-ui, sans-serif', color: styles.getPropertyValue('--chart-text').trim(), fontSize: 12 },
    color: ['#3279bd', '#448d86', '#ad8044', '#9e6686'],
    aria: { enabled: true, decal: { show: false }, label: { description: props.label } },
    ...props.option,
  }, { notMerge: true })
}
function applyTheme() {
  chart?.dispose()
  chart = init(element.value!, theme.matches ? 'dark' : undefined, { renderer: 'canvas', locale: locale.value === 'en' ? 'EN' : 'ZH' })
  chart.on('click', 'series', (event: ECElementEvent) => {
    if (props.timeHover) {
      // A symbol identifies the exact sample. On the line, resolve the interval at the pointer.
      if (Array.isArray(event.value)) emit('timeSelect', Number(event.value[0]))
      else if (event.event) emit('timeSelect', chart!.convertFromPixel({ xAxisIndex: 0 }, event.event.offsetX) as number)
    } else emit('select', event.dataIndex)
  })
  if (props.timeHover) {
    chart.getZr().on('mousemove', event => {
      const { offsetX: x, offsetY: y } = event
      if (!chart!.containPixel({ gridIndex: 0 }, [x, y])) { emit('timeHover', null); return }
      const timestamp = chart!.convertFromPixel({ xAxisIndex: 0 }, x) as number
      const nearby = chart!.convertFromPixel({ xAxisIndex: 0 }, x + 12) as number
      emit('timeHover', { timestamp, tolerance: Math.abs(nearby - timestamp) })
    })
    chart.getZr().on('globalout', () => emit('timeHover', null))
  }
  render()
}
onMounted(() => {
  applyTheme()
  observer = new ResizeObserver(() => chart?.resize())
  observer.observe(element.value!)
  theme.addEventListener('change', applyTheme)
  reducedMotion.addEventListener('change', render)
})
watch(locale, applyTheme, { flush: 'post' })
watch(() => [props.option, props.animations, props.label], render)
onBeforeUnmount(() => { observer?.disconnect(); chart?.dispose(); theme.removeEventListener('change', applyTheme); reducedMotion.removeEventListener('change', render) })
</script>
<template><div ref="chartElement" class="chart" :style="{ height: `${height ?? 210}px` }" role="img" :aria-label="label" :tabindex="itemCount ? 0 : undefined" @keydown="inspect" @blur="chart?.dispatchAction({ type: 'hideTip' })" /></template>

import type { SessionCosts } from '@/types'
import { locale, t } from './i18n'
import { costParts, dateTimeKey, dayKey, money, percent, serviceName, shiftDay, shortTokens, startOfDay, summaryMoney, tokenCoverage, tokenParts, type Summary } from './usage'

export const sections = {
  stats: '使用统计', tokens: 'Token 构成', trend: '用量趋势', models: '模型排行',
  activity: '活动热力图', cost: '估算费用', performance: '性能分析', projects: '项目排行',
} as const
export type Section = keyof typeof sections
export const heatmaps = { week: '按周', calendar: '月历', strip: '条带' } as const
export type Heatmap = keyof typeof heatmaps
export type Ranking = { name: string; tokens: number }[]
export type Medians = [number | null, number | null]
export interface ShareUsage {
  total: Summary
  unpricedTokens: number
  costs?: SessionCosts
  buckets: { from: number; to: number; total: Summary }[]
  byHour: boolean
}

function activityDays(buckets: ShareUsage['buckets']) {
  const totals = new Map<string, number>()
  for (const point of buckets) {
    const key = dayKey(new Date(point.from * 1000))
    totals.set(key, (totals.get(key) ?? 0) + point.total.tokens)
  }
  const days = []
  const end = buckets.at(-1)!.to
  // 全部历史的趋势会跳过空日期，日历需要补回这些日期才能对齐星期。
  for (let date = startOfDay(new Date(buckets[0]!.from * 1000)); date.getTime() / 1000 < end; date = shiftDay(date, 1)) {
    days.push({ date, tokens: totals.get(dayKey(date)) ?? 0 })
  }
  return days
}

export function drawUsageImage(canvas: HTMLCanvasElement, icon: HTMLImageElement, data: ShareUsage & {
  service: string; model: string; models: Ranking; projects: Ranking; medians: Medians; afterFirst: boolean
}, order: Section[], light: boolean, style: Heatmap) {
  const { total, buckets, byHour, models, projects } = data
  const days = order.includes('activity') ? activityDays(buckets) : []
  const offset = days.length ? (days[0]!.date.getDay() + 6) % 7 : 0
  const calendar = style === 'calendar'
  const columns = style === 'strip' ? 30 : 7
  const rows = Math.ceil((days.length + (style === 'strip' ? 0 : offset)) / columns)
  const rowHeight = calendar ? 34 : style === 'week' ? 18 : 38
  const heights = {
    stats: 100, tokens: 130, cost: 162, trend: 190, performance: 118,
    models: 63 + models.length * 38, projects: 63 + projects.length * 38,
    activity: (style === 'strip' ? 95 : 90) + rowHeight * rows,
  }
  const height = order.reduce((sum, key) => sum + heights[key], 152)
  const ink = light ? '#142637' : '#f4f8fc', muted = light ? '#506576' : '#a5b7c8'
  const line = light ? '#dbe5eb' : '#2c3b49', blue = light ? '#2875c0' : '#60afff'
  const teal = light ? '#008477' : '#48d6bc', purple = light ? '#815ad4' : '#b798ff'
  const c = canvas.getContext('2d')!
  canvas.width = 1600
  canvas.height = height * 2
  c.scale(2, 2)
  let y = 0
  function rect(x: number, top: number, w: number, h: number, color: string, radius = 0) {
    c.fillStyle = color
    c.beginPath()
    c.roundRect(x, y + top, w, h, radius)
    c.fill()
  }
  function text(value: string, x: number, top: number, size = 18, color = muted, weight = 500, align: CanvasTextAlign = 'left', width = 728) {
    c.fillStyle = color
    c.font = weight + ' ' + size + 'px system-ui, sans-serif'
    c.textAlign = align
    c.fillText(value, x, y + top, width)
  }
  rect(0, 0, 800, height, light ? '#f9fcff' : '#101c28')
  c.drawImage(icon, 32, 24, 36, 36)
  text('Codex Quota', 76, 49, 20, ink, 650)
  const first = new Date(buckets[0]!.from * 1000), last = new Date(buckets.at(-1)!.to * 1000 - 1)
  const stamp = (d: Date) => byHour ? dateTimeKey(d).replace('T', ' ') : dayKey(d)
  const range = stamp(first) === stamp(last) ? stamp(first) : stamp(first) + ' – ' + stamp(last)
  text(serviceName(data.service) + '   /   ' + range, 764, 48, 18, muted, 500, 'right', 510)
  rect(36, 78, 728, 1, line)
  text(t(total.incomplete ? '已知用量' : '总 Tokens') + (data.model ? ' · ' + data.model : ''), 36, 126, 21, muted, 500, 'left', 400)
  text(shortTokens(total.tokens), 764, 131, 44, ink, 700, 'right', 310)
  y = 152

  function stats() {
    const stats = [[t('对话数'), total.sessions.toLocaleString(locale.value)], [t('记录数'), total.count.toLocaleString(locale.value)], [t('缓存命中率'), percent(total.hitRate)]] as const
    stats.forEach(([name, value], i) => {
      text(name, 36 + i * 284, 33)
      text(value, 36 + i * 284, 78, 32, i === 2 ? teal : ink, 650)
    })
  }

  function breakdown(cost: boolean) {
    const parts = cost ? costParts(total, data.costs) : tokenParts(total)
    const sum = cost ? Number(total.amount) : total.tokens
    let x = 36
    if (cost) {
      text(summaryMoney(total), 764, 36, 26, ink, 650, 'right')
      text(t('已计价 {priced}/{count} 条', { priced: total.priced, count: total.count }), 36, 140, 17)
      text(t('Token 计价覆盖率') + ' ' + tokenCoverage(total.tokens, data.unpricedTokens), 764, 140, 17, muted, 500, 'right')
    }
    rect(36, 51, 728, 11, line)
    parts.forEach(({ value, label, color }, i) => {
      const w = sum && value ? value / sum * 728 : 0
      rect(x, 51, w, 11, color)
      x += w
      const left = 36 + i * 186
      rect(left, 77, 11, 11, color, 3)
      text(label, left + 18, 88, 16)
      text(value == null ? '—' : cost ? money(value) : shortTokens(value), left, 113, 19, ink, 600, 'left', 164)
    })
  }

  function trend() {
    text(t(byHour ? '每小时' : '每日') + ' Tokens', 764, 35, 17, muted, 500, 'right')
    const peak = Math.max(1, ...buckets.map(b => b.total.tokens))
    const step = 728 / buckets.length
    const width = Math.min(38, step * .75)
    const labels = Math.min(5, buckets.length)
    rect(36, 141, 728, 1, line)
    buckets.forEach(({ total }, i) => {
      const h = 92 * total.tokens / peak
      if (h) rect(36 + step * (i + .5) - width / 2, 141 - h, width, h, blue, 3)
    })
    for (let i = 0; i < labels; i++) {
      const index = Math.round(i * (buckets.length - 1) / Math.max(1, labels - 1))
      const date = new Date(buckets[index]!.from * 1000)
      const label = byHour ? dateTimeKey(date).slice(11) : dayKey(date).slice(5)
      text(label, 36 + Math.min(698, Math.max(30, step * (index + .5))), 168, 16, muted, 450, 'center')
    }
  }

  function ranking(ranking: Ranking) {
    text(t('Tokens 占比'), 764, 35, 17, muted, 500, 'right')
    ranking.forEach(({ name, tokens }, i) => {
      const top = 71 + i * 38, share = total.tokens ? tokens / total.tokens : null
      text(name, 36, top, 19, ink, 500, 'left', 260)
      rect(312, top - 12, 200, 11, line, 5)
      if (share) rect(312, top - 12, 200 * share, 11, [blue, teal, purple][i]!, 5)
      text(shortTokens(tokens), 655, top, 18, ink, 550, 'right', 134)
      text(percent(share), 764, top, 18, muted, 500, 'right')
    })
  }

  function activity() {
    const peak = Math.max(...days.map(day => day.tokens))
    text(t('活跃 {days} 天 · 峰值 {peak}', { days: days.filter(day => day.tokens).length, peak: shortTokens(peak) }), 764, 35, 17, muted, 500, 'right')
    const strip = style === 'strip'
    const step = 728 / columns
    const weekday = new Intl.DateTimeFormat(locale.value, { weekday: 'short' })
    if (!strip) for (let i = 0; i < 7; i++) {
      text(weekday.format(shiftDay(days[0]!.date, i - offset)), 36 + (i + .5) * step, 63, 16, muted, 500, 'center')
    }
    days.forEach(({ tokens, date }, i) => {
      const index = i + (strip ? 0 : offset)
      const left = 36 + index % columns * step
      const top = (strip ? 55 : 74) + Math.floor(index / columns) * rowHeight
      const intensity = tokens ? .18 + .82 * Math.sqrt(tokens / peak) : 0
      c.globalAlpha = intensity || 1
      rect(left, top, step - 4, rowHeight - 4, tokens ? teal : line, 4)
      c.globalAlpha = 1
      if (calendar) {
        const label = !i || date.getDate() === 1 ? dayKey(date).slice(5) : String(date.getDate())
        const color = intensity > .6 ? light ? '#fff' : '#0b2826' : ink
        text(label, left + step / 2 - 2, top + 21, 17, color, 550, 'center')
      }
    })
    if (strip) {
      text(dayKey(first).slice(5), 36, heights.activity - 15, 16)
      text(dayKey(last).slice(5), 764, heights.activity - 15, 16, muted, 500, 'right')
    }
  }

  function performance() {
    const [wait, speed] = data.medians
    text(t(data.afterFirst ? '首字后' : '端到端'), 764, 35, 17, muted, 500, 'right')
    text(t('首字中位数'), 36, 85)
    text(wait == null ? '—' : wait.toFixed(2) + ' ' + t('秒'), 180, 85, 27, ink, 650)
    text(t('速度中位数'), 405, 85)
    text(speed == null ? '—' : speed.toFixed(1) + ' t/s', 764, 85, 27, ink, 650, 'right')
  }

  const draw = {
    stats, tokens: () => breakdown(false), cost: () => breakdown(true), trend,
    models: () => ranking(models), projects: () => ranking(projects), activity, performance,
  }
  const ends = new Map<Section, number>()
  for (const section of order) {
    rect(36, 0, 728, 1, line)
    if (section !== 'stats') text(t(sections[section]), 36, 35, 21, ink, 650)
    draw[section]()
    y += heights[section]
    ends.set(section, y)
  }
  return ends
}

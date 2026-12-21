import type { UsageRecord, UsageService } from '@/types'
import { cacheHitRate, knownTokens, reportedTokenCount } from './usage'

export interface ModelPerformance {
  service: UsageService
  model: string
  speed: number | null
  samples: number
  median: number | null
  p95: number | null
  firstSamples: number
  slowFirst: number
}
export const filters = [
  { key: 'all', label: '全部', column: null },
  { key: 'slowFirst', label: '慢首字', column: 'firstToken' },
  { key: 'lowSpeed', label: '低速', column: 'speed' },
  { key: 'largeOutput', label: '大输出', column: 'output' },
  { key: 'lowCache', label: '低缓存', column: 'hitRate' },
] as const
export type RecordFilter = typeof filters[number]['key']
export const recordHitRate = (r: UsageRecord) => knownTokens(r) ? cacheHitRate(r.tokens) : null

export function previewSpeed(record: UsageRecord, afterFirst: boolean) {
  if (afterFirst) return record.service === 'antigravity' ? null : record.speed
  const duration = record.estimatedDuration
  const output = reportedTokenCount(record, 'output')
  return output && duration && duration >= 1 && output <= 10000 * duration ? output / duration : null
}

export function previewMatches(r: UsageRecord, key: RecordFilter, afterFirst: boolean) {
  switch (key) {
    case 'all': return true
    case 'slowFirst': return (r.estimatedFirstToken ?? 0) >= 3
    case 'lowSpeed': return r.speed !== null && r.speed < (afterFirst ? 30 : 20)
    case 'largeOutput': return (reportedTokenCount(r, 'output') ?? 0) >= 4000
    case 'lowCache': return (recordHitRate(r) ?? 1) < .5
  }
}

export function median(values: number[]) {
  const n = values.length
  if (!n) return null
  return (values[Math.floor((n - 1) / 2)]! + values[Math.floor(n / 2)]!) / 2
}

export function previewPerformance(records: UsageRecord[], afterFirst: boolean): ModelPerformance[] {
  const groups = new Map<string, UsageRecord[]>()
  for (const r of records) {
    const key = r.service + ':' + r.model
    const rows = groups.get(key) ?? []
    rows.push(r)
    groups.set(key, rows)
  }
  return [...groups.values()].map(rows => {
    const first = rows[0]!
    const { speeds, waits } = performanceSamples(rows, afterFirst)
    return {
      service: first.service as UsageService, model: first.model,
      speed: median(speeds), samples: speeds.length,
      median: median(waits), firstSamples: waits.length,
      p95: waits.length >= 20 ? waits[Math.ceil(waits.length * .95) - 1]! : null,
      slowFirst: waits.filter(wait => wait >= 3).length,
    }
  })
}

export function performanceSamples(rows: UsageRecord[], afterFirst: boolean) {
  const speeds = rows.map(r => previewSpeed(r, afterFirst)).filter(v => v !== null).sort((a, b) => a - b)
  const waits = rows.map(r => r.estimatedFirstToken).filter(v => v != null).sort((a, b) => a - b)
  return { speeds, waits }
}

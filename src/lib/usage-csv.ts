import type { UsageRecord } from '@/types'
import { billingTier, reportedTokenCount } from './usage'

const header = 'timestamp,service,model,service_tier,tier_source,input_tokens,output_tokens,cached_tokens,cache_write_tokens,total_known_tokens,cost_usd,first_token_seconds,speed_basis,output_tokens_per_second'
const tokenKinds = ['input', 'output', 'cached', 'cacheWrite'] as const

function tierSource(record: UsageRecord) {
  if (record.service === 'antigravity') return 'not_applicable'
  if (record.serviceTierReported === true && record.serviceTier) return 'reported'
  if (billingTier(record) === 'Standard') return 'estimated'
  return 'unknown'
}

function csvField(value: string | number | null) {
  if (value === null) return ''
  const field = String(value)
  return /[",\r\n]/.test(field) ? '"' + field.replaceAll('"', '""') + '"' : field
}

export function usageRecordsCsv(records: readonly UsageRecord[], afterFirst: boolean): string {
  const rows = [header]
  for (const record of records) {
    const counts = tokenKinds.map(kind => reportedTokenCount(record, kind))
    const known = counts.filter(count => count !== null)
    const total = known.length ? known.reduce((sum, count) => sum + count, 0) : null
    const cost = record.cost !== null && /^0(?:\.0+)?$/.test(record.cost) ? '0' : record.cost
    rows.push([
      new Date(record.date * 1000).toISOString(), record.service, record.model,
      record.service === 'antigravity' ? null : record.serviceTier, tierSource(record),
      ...counts, total, cost, record.estimatedFirstToken ?? null, afterFirst ? 'after_first' : 'end_to_end', record.speed,
    ].map(csvField).join(','))
  }
  return '\uFEFF' + rows.join('\r\n') + '\r\n'
}

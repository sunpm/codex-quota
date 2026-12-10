import { t } from './i18n'
import type { UsageRecord } from '@/types'

// Keep numbering across filters and live scans without persisting identifiers.
const sessions = new Map<string, number>()
const projects = new Map<string, number>()

function numberFor(index: Map<string, number>, key: string) {
  if (!index.has(key)) index.set(key, index.size + 1)
  return String(index.get(key)).padStart(2, '0')
}

export function privateSession(service: string, session: string) {
  return t('对话 {number}', { number: numberFor(sessions, service + ':' + session) })
}

export function privateProject(record: UsageRecord, roots: Record<string, string>) {
  const root = roots[record.project] ?? record.project
  return root ? t('项目 {number}', { number: numberFor(projects, record.service + ':' + root) }) : t('未知项目')
}

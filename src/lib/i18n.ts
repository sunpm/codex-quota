import { computed } from 'vue'
import { usePreferredLanguages } from '@vueuse/core'
import { snapshot } from './app'
import type { QuotaRetry, UpdateState } from '@/types'
import appMessages from '@/locales/app'
import settingsMessages from '@/locales/settings'
import usageMessages from '@/locales/usage'
import diagnostics from '@/locales/backend.json'

export type Language = 'zh-CN' | 'en'
export type LanguagePreference = Language | 'system'

const browserLanguages = usePreferredLanguages()
export const locale = computed<Language>(() => {
  const { settings, systemLanguage } = snapshot.value
  if (settings.language !== 'system') return settings.language
  return systemLanguage ?? (/^zh(?:-|$)/i.test(browserLanguages.value[0] ?? '') ? 'zh-CN' : 'en')
})

const english = { ...appMessages, ...settingsMessages, ...usageMessages }
export type Message = keyof typeof english
type Parameters = Record<string, string | number>

function interpolate(text: string, values: Parameters) {
  return text.replace(/\{(\w+)\}/g, (token, name: string) => String(values[name] ?? token))
}

export function t(key: Message, values?: Parameters): string {
  const text = locale.value === 'en' ? english[key] : key
  return values ? interpolate(text, values) : text
}

// Existing IPC diagnostics arrive as strings. Match only complete application messages.
const backendTemplates = Object.entries(diagnostics).filter(([source]) => source.includes('{')).map(([source, translation]) => {
  const parts = source.split(/(\{\w+\})/g)
  const pattern = parts.map(part => part.startsWith('{')
    ? '(?<' + part.slice(1, -1) + '>.+?)'
    : part.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('')
  return { pattern: new RegExp('^' + pattern + '$', 's'), translation }
})
export function backendText(message: string): string {
  if (snapshot.value.settings.privacyMode && message.startsWith('Antigravity：会话 ')) {
    message = message.replace(/^Antigravity：会话 .+? 的生成索引/, 'Antigravity：会话 — 的生成索引')
  }
  if (locale.value !== 'en') return message
  if (Object.hasOwn(diagnostics, message)) return diagnostics[message as keyof typeof diagnostics]
  for (const { pattern, translation } of backendTemplates) {
    const match = pattern.exec(message)
    if (match?.groups) return interpolate(translation, match.groups)
  }
  return message
}

export function updateDownloadLabel({ downloadedBytes, totalBytes }: UpdateState) {
  const progress = totalBytes == null ? '' : ` ${Math.round(downloadedBytes / totalBytes * 100)}%`
  return t('正在下载{progress}', { progress })
}

export function quotaRefreshStatus({ error, retry }: { error: string | null; retry?: QuotaRetry | null }, now: number) {
  const message = error && backendText(error)
  if (!retry || retry.at <= now) return { limited: false, message }
  const date = new Date(Math.ceil(retry.at) * 1000)
  const sameDay = date.toDateString() === new Date(now * 1000).toDateString()
  const time = date.toLocaleString(locale.value, {
    ...(!sameDay && { month: 'short', day: 'numeric' }),
    hour: '2-digit', minute: '2-digit', second: '2-digit', hourCycle: 'h23',
  })
  return retry.limited
    ? { limited: true, message: t('请求过于频繁，{time} 可再次刷新。', { time }) }
    : { limited: false, message: message && t('{error} {time} 自动重试。', { error: message, time }) }
}

import { computed } from 'vue'
import { usePreferredLanguages } from '@vueuse/core'
import { snapshot } from './app'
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

export function quotaErrorText(message: string, retrySeconds?: number | null) {
  const error = backendText(message)
  return retrySeconds == null ? error : t('{error} {seconds} 秒后重试。', { error, seconds: retrySeconds })
}

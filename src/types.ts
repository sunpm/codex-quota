import type { DetailColumnId } from './lib/detail-columns'
import type { Language, LanguagePreference } from './lib/i18n'

export type Page = 'overview' | 'details' | 'quota' | 'settings'
export type SettingsSection = 'general' | 'monitoring' | 'usage'
export type Metric = 'tokens' | 'cost'
export interface UsageSummary {
  tokens: number
  count: number
  priced: number
  unpriced: number
  amount: string
  hitRate: number | null
  incomplete: number
}
export interface TraySummary {
  last24h: UsageSummary
  last30d: UsageSummary
  total: UsageSummary
  days: UsageSummary[]
}
export interface ModelUsage { count: number; unpriced: number }

export type UsageService = 'codex' | 'antigravity'
export type ServiceFilter = UsageService | 'all'
export interface ChartTimeHover { timestamp: number; tolerance: number }
export interface NotificationStatus {
  permission: 'system' | 'granted' | 'denied' | 'prompt'
  alertStyle: 'persistent' | 'banner' | 'disabled' | 'unknown'
}
export interface Settings {
  language: LanguagePreference
  monitoringEnabled: boolean
  antigravityEnabled: boolean
  antigravitySource: 'ide' | 'desktop' | 'cli'
  antigravityAnnouncementNotifications: boolean
  antigravityShowTray: boolean
  recoveryNotifications: boolean
  lowQuotaNotifications: boolean
  lowQuotaThresholds: { fiveHour: number; weekly: number; other: number }
  resetCreditReminders: boolean
  resetCreditReminderMinutes: number[]
  quotaResetReminders: boolean
  quotaResetReminderMinutes: number[]
  announcementNotifications: boolean
  showTray: boolean
  privacyMode: boolean
  hideDockOnClose: boolean
  cmdQClosesWindow: boolean
  launchAtLogin: boolean
  animations: boolean
  refreshInterval: number
  automaticUpdates: boolean
  todayMetrics: string[]
  trayTodayMetrics: string[]
  detailColumns: DetailColumnId[]
}
export interface UsageTokens { input: number; output: number; cached: number; cacheWrite: number; cacheWriteLong: number; cacheWriteReported?: boolean | null; inputReported?: boolean | null; outputReported?: boolean | null; cachedReported?: boolean | null }
export interface UsageRecord {
  id: string; service: string; session: string; project: string; model: string; date: number
  tokens: UsageTokens; reasoningEffort?: string | null; serviceTier: string; isUSOnly: boolean; serviceTierReported?: boolean | null
  estimatedDuration?: number | null; estimatedFirstToken?: number | null; speed: number | null; cost: string | null
}
export interface CostComponent { kind: 'input' | 'output' | 'cached' | 'cacheWrite' | 'cacheWriteLong'; tokens: number; rate: string | null; amount: string | null }
export type SessionTokenKind = Exclude<CostComponent['kind'], 'cacheWriteLong'>
export type SessionCosts = Partial<Record<SessionTokenKind, string>>
export interface CostBreakdown {
  unpricedReason: 'unknownModel' | 'missingTokens' | 'unknownCacheDuration' | 'unsupportedTier' | 'missingRates' | 'missingLongContextRates' | 'missingMultiplier' | null
  pricingModel: string | null; longContext: boolean; contextThreshold: number | null
  multiplier: string | null; components: CostComponent[]; total: string | null
}
export interface TokenRates { input: string | null; output: string | null; cached: string | null; cacheWrite: string | null; cacheWriteLong: string | null }
export interface ModelPricing {
  service: string; model: string; rates: TokenRates; contextThreshold: number | null
  longContextRates: TokenRates | null; fastMultiplier: string | null; ultrafastMultiplier: string | null; custom?: boolean
}
export interface QuotaRetry { at: number; limited: boolean }
export interface QuotaWindow { id: string; bucket: string; name: string; usedPercent: number; durationMinutes: number | null; resetsAt: number | null; label: string | null }
export interface ResetCredit { id: string; resetType: string; status: string; expiresAt: number | null }
export type CodexCredits = { kind: 'balance'; balance: string } | { kind: 'unlimited' }
export interface QuotaSeries { window: QuotaWindow; points: { date: number; usedPercent: number; segment: number; resetsAt?: number; startsNewCycle?: boolean }[] }
export interface Announcement {
  id: string; type: string; displayLabel: string | null; status: string
  presentation: { status: string; scopeLabel: string | null } | null
  confirmedAt: number | null; confirmationBasis: string | null
  schedule: { through: number; label: string } | null; estimate: { through: number; label: string } | null
  updatedAt: number; posts: { id: string; publishedAt: number; text: string; url: string }[]
}
export interface AntigravityBucket { id: string; name: string; window: string | null; remainingPercent: number | null; resetsAt: number | null; disabled: boolean }
export interface AntigravityGroup { name: string; buckets: AntigravityBucket[] }
export interface AnnouncementSnapshot { events: Announcement[]; error: string | null; sourceStatus: string | null; refreshing: boolean; lastSuccess: number | null }
export interface UpdateState {
  status: 'idle' | 'checking' | 'available' | 'current' | 'downloading' | 'installing' | 'installError' | 'error'
  version: string | null; publishedAt: number | null; notes: string | null; error: string | null; canInstall: boolean
  downloadedBytes: number; totalBytes: number | null
}
export interface AppSnapshot {
  systemLanguage?: Language
  error?: string | null
  settings: Settings
  quota: { planType?: string | null; retry?: QuotaRetry | null; windows: QuotaWindow[]; individualLimit: { remainingPercent: number; resetsAt: number | null } | null; credits: CodexCredits | null; resetCredits: { availableCount: number; credits: ResetCredit[] | null } | null; history: Record<string, QuotaSeries>; error: string | null; lastSuccess: number | null; refreshing: boolean }
  announcements: AnnouncementSnapshot
  antigravity: { retry?: QuotaRetry | null; groups: AntigravityGroup[]; error: string | null; lastSuccess: number | null; refreshing: boolean; requiresAction: boolean }
  antigravityAnnouncements: AnnouncementSnapshot
  usage: { services?: UsageService[]; recordCount?: number; firstRecordAt?: number | null; records: UsageRecord[]; projectRoots: Record<string, string>; sessionTitles: Record<string, string>; codexThreadParents: Record<string, string>; localCodexThreads: string[]; warnings: string[]; scannedAt: number | null; fileCount: number; refreshing: boolean; source: string }
  prices: ModelPricing[]
  priceDate: string
  googlePriceDate?: string
  updatingPrices: boolean
  priceUpdateError: string | null
  version: string
  platform: string
  update: UpdateState
  installedReleaseNotes: string | null
  notificationGuideShown: boolean
}

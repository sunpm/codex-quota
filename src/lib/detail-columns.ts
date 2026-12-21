import { useLocalStorage } from '@vueuse/core'
import type { Message } from './i18n'

export const detailColumnLabels = {
  model: '模型',
  tokens: '总 Tokens',
  cost: '估算费用',
  input: '新增输入',
  output: '输出',
  cached: '缓存命中',
  cacheWrite: '缓存写入',
  speed: '速度',
  firstToken: '首字',
  hitRate: '缓存命中率',
  session: '对话',
  project: '项目',
  service: '服务',
  billingTier: '计费档位',
} as const satisfies Record<string, Message>

export type DetailColumnId = keyof typeof detailColumnLabels
export const isIdentityColumn = (id: DetailColumnId) => id === 'session' || id === 'project'
export const defaultColumnOrder = Object.keys(detailColumnLabels) as DetailColumnId[]
export const defaultDetailColumns: DetailColumnId[] = defaultColumnOrder.filter(id => id !== 'cacheWrite' && id !== 'billingTier')

export const detailColumnOrder = useLocalStorage<DetailColumnId[]>('usage.detail.order.v1', defaultColumnOrder, {
  writeDefaults: false,
  serializer: {
    read(raw) {
      const saved: unknown = JSON.parse(raw)
      if (!Array.isArray(saved)) return defaultColumnOrder
      const order = saved.filter((id): id is DetailColumnId => defaultColumnOrder.includes(id))
      return [...new Set([...order, ...defaultColumnOrder])]
    },
    write: JSON.stringify,
  },
})

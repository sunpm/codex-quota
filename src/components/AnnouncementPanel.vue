<script setup lang="ts">
import { computed } from 'vue'
import { backendText, t } from '@/lib/i18n'
import { ArrowUpRight } from '@lucide/vue'
import type { Announcement, AnnouncementSnapshot } from '@/types'
import { dateText } from '@/lib/usage'
import { openExternal } from '@/lib/app'
import antigravityIcon from '@/assets/antigravity.svg?url'

const props = defineProps<{
  feed?: AnnouncementSnapshot
  service?: 'Codex' | 'Antigravity' | 'all'
  now: number
  codexFeed?: AnnouncementSnapshot
  antigravityFeed?: AnnouncementSnapshot
}>()

const activeService = computed(() => props.service ?? 'Codex')
const source = computed(() => activeService.value === 'Antigravity' ? 'antigravity-reset' : 'codex-reset')

interface MergedItem {
  service: 'Codex' | 'Antigravity'
  event: Announcement
  post?: Announcement['posts'][number]
}

const announcements = computed<MergedItem[]>(() => {
  if (activeService.value === 'all') {
    const list: MergedItem[] = []
    for (const event of props.codexFeed?.events ?? []) {
      const post = event.posts.slice().sort((a, b) => b.publishedAt - a.publishedAt)[0]
      list.push({ service: 'Codex', event, post })
    }
    for (const event of props.antigravityFeed?.events ?? []) {
      const post = event.posts.slice().sort((a, b) => b.publishedAt - a.publishedAt)[0]
      list.push({ service: 'Antigravity', event, post })
    }
    return list.sort((a, b) => b.event.updatedAt - a.event.updatedAt).slice(0, 4)
  }
  return (props.feed?.events ?? []).slice().sort((a, b) => b.updatedAt - a.updatedAt).slice(0, 3).map(event => ({
    service: activeService.value as 'Codex' | 'Antigravity',
    event,
    post: event.posts.slice().sort((a, b) => b.publishedAt - a.publishedAt)[0],
  }))
})

const isRefreshing = computed(() => {
  if (activeService.value === 'all') return Boolean(props.codexFeed?.refreshing || props.antigravityFeed?.refreshing)
  return Boolean(props.feed?.refreshing)
})

const errorMessage = computed(() => {
  if (activeService.value === 'all') return props.codexFeed?.error ?? props.antigravityFeed?.error ?? props.codexFeed?.sourceStatus ?? props.antigravityFeed?.sourceStatus
  return props.feed?.error ?? props.feed?.sourceStatus
})

function status(item: MergedItem) {
  const event = item.event
  if (event.status === 'confirmed') return event.confirmationBasis === 'source_post' ? t('{name} 已确认', { name: item.service === 'Codex' ? 'Tibo' : 'Varun' }) : event.confirmationBasis === 'receipt_review' ? t('AIHOT 到账核实') : t('公告已确认')
  if (event.presentation?.status === 'likely_completed' || event.presentation?.status === 'expired_unconfirmed' || (event.estimate?.through ?? event.schedule?.through ?? Infinity) < props.now) return t('已过预计时间，未确认')
  return event.presentation?.status === 'in_progress' ? t('正在生效') : t('已预告')
}
</script>

<template>
  <section class="surface announcement-surface">
    <div class="section-heading">
      <div class="service-title-group">
        <template v-if="activeService === 'all'">
          <h2>{{ t('公开重置动态') }}</h2>
        </template>
        <template v-else>
          <span v-if="activeService === 'Codex'" class="service-icon codex-icon" aria-hidden="true" />
          <img v-else class="service-icon" :src="antigravityIcon" alt="" aria-hidden="true" />
          <h2>{{ t('{service} 重置动态', { service: activeService }) }}</h2>
        </template>
      </div>
      <button class="text-link" @click="openExternal(`https://aihot.news/${source}`)">AIHOT <ArrowUpRight :size="13" /></button>
    </div>
    <p class="muted">{{ t('公开公告，不代表个人额度已恢复。') }}</p>
    <p v-if="errorMessage" class="notice warning" role="status">{{ backendText(errorMessage) }}</p>
    <div v-if="!announcements.length" class="empty-state announcement-empty">{{ isRefreshing ? t('正在读取公开动态…') : t('暂无公开动态') }}</div>
    <article v-for="{ service: itemService, event, post } in announcements" :key="event.id" class="announcement">
      <div class="section-heading">
        <div class="announcement-title">
          <span v-if="activeService === 'all'" class="announcement-service-tag" :class="itemService === 'Codex' ? 'tag-codex' : 'tag-antigravity'">{{ itemService }}</span>
          <h3>{{ event.displayLabel ?? (event.type === 'reset_credit' ? t('发放重置卡') : t('额度重置')) }}</h3>
        </div>
        <span>{{ status({ service: itemService, event, post }) }}</span>
      </div>
      <p v-if="event.presentation?.scopeLabel" class="muted">{{ t('适用范围 · {scope}', { scope: event.presentation.scopeLabel }) }}</p><p v-if="post">{{ post.text }}</p>
      <div class="announcement-footer"><span v-if="!post">{{ dateText(event.updatedAt) }}</span><span v-if="post">{{ t('原帖 · {date}', { date: dateText(post.publishedAt) }) }}</span><button v-if="post" class="text-link" @click="openExternal(post.url)">{{ t('查看原帖') }} <ArrowUpRight :size="13" /></button></div>
      <p v-if="event.status === 'announced' && event.schedule" class="muted">{{ t('预告 · {time}', { time: event.schedule.label }) }}</p><p v-else-if="event.status === 'announced' && event.estimate" class="muted">{{ t('AIHOT 估计 · {time}', { time: event.estimate.label }) }}</p>
    </article>
  </section>
</template>

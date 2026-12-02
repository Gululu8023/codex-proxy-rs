<script setup lang="ts">
import type { GuardSettingsSection } from './components/GuardSettingsDialog.vue'
import type { GuardLocks, GuardPage, GuardProfiles, GuardRecord, GuardSettings } from '@/api/modules/claude'
import type { MetricCardView } from '@/views/dashboard/presenter'
import { defineTableColumns, ZButton, ZCard, ZIconButton, ZTable } from '@codex-proxy/ui'
import { ArrowRight, Ban, ChevronRight, FileText, Globe, GraduationCap, Lock, RefreshCw, ScrollText, Shield, SlidersHorizontal, TriangleAlert } from '@lucide/vue'
import { computed, onMounted, ref, shallowRef } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import { getGuardCandidates, getGuardLocks, getGuardProfiles, getGuardRecords, getGuardSettings } from '@/api/modules/claude'
import { useRequestState } from '@/composables/useRequestState'
import MetricCard from '@/views/dashboard/components/MetricCard.vue'
import { GUARD_ACTIONS_TARGET } from './actions'
import { useGuardCategoryCatalog } from './category'
import Evaluation from './components/Evaluation.vue'
import GuardActionCell from './components/GuardActionCell.vue'
import GuardHelp from './components/GuardHelp.vue'
import GuardHitCell from './components/GuardHitCell.vue'
import GuardKeyCell from './components/GuardKeyCell.vue'
import GuardRecordDetail from './components/GuardRecordDetail.vue'
import GuardSettingsDialog from './components/GuardSettingsDialog.vue'
import { useGuardDisplay } from './display'

const { t } = useI18n({ useScope: 'global' })
const router = useRouter()
const { protocolLabel } = useGuardDisplay()
const { catalog } = useGuardCategoryCatalog()
const request = useRequestState()
const { loading, error } = request
const settings = shallowRef<GuardSettings | null>(null)
const records = shallowRef<GuardPage | null>(null)
const pending = shallowRef<number | null>(null)
const topProfile = shallowRef<GuardProfiles['items'][number] | null>(null)
const locks = shallowRef<GuardLocks | null>(null)
const earliestLock = shallowRef<string | null>(null)
// 待办来源任一失败时状态未知，不能把空列表说成「暂无需要处理的事项」。
const todoIncomplete = shallowRef(false)
const dialogOpen = ref(false)
const dialogSection = ref<GuardSettingsSection>()
const selected = shallowRef<GuardRecord | null>(null)
const detailOpen = ref(false)
const rules = computed(() => new Map(catalog.value?.rules.map(rule => [rule.id, rule]) ?? []))
const config = computed(() => settings.value?.config)

async function load() {
  const id = request.start()
  const end = new Date().toISOString()
  const start = new Date(Date.parse(end) - 24 * 3600000).toISOString()
  // 各区块独立取数，某个接口失败只让对应区块空着，错误统一显示在页首。
  const [settingsResult, recordsResult, pendingResult, profilesResult, locksResult] = await Promise.allSettled([
    getGuardSettings({ signal: request.signal }),
    getGuardRecords({ start, end, page: 1, pageSize: 5 }, { signal: request.signal }),
    getGuardCandidates({ status: 'pending', page: 1, pageSize: 1 }, { signal: request.signal }),
    getGuardProfiles({ page: 1, pageSize: 1 }, { signal: request.signal }),
    getGuardLocks({ page: 1, pageSize: 1 }, { signal: request.signal }),
  ])
  if (!request.isCurrent(id))
    return
  settings.value = settingsResult.status === 'fulfilled'
    ? settingsResult.value
    : null
  records.value = recordsResult.status === 'fulfilled'
    ? recordsResult.value
    : null
  pending.value = pendingResult.status === 'fulfilled'
    ? pendingResult.value.total
    : null
  topProfile.value = profilesResult.status === 'fulfilled'
    ? profilesResult.value.items[0] ?? null
    : null
  locks.value = locksResult.status === 'fulfilled'
    ? locksResult.value
    : null
  // 新数量到达时先清掉上一轮的到期时间，避免末页查询期间显示「新数量＋旧时间」。
  earliestLock.value = null
  todoIncomplete.value = [pendingResult, profilesResult, locksResult].some(result => result.status === 'rejected')
  const earliest = await loadEarliestLock(id)
  if (!request.isCurrent(id))
    return
  earliestLock.value = earliest
  for (const result of [
    settingsResult,
    recordsResult,
    pendingResult,
    profilesResult,
    locksResult,
  ]) {
    if (result.status === 'rejected')
      request.fail(id, result.reason)
  }
  request.finish(id)
}
/** 后端分页要求 page × pageSize 不超过该值，超出时末页不可达。 */
const LOCK_PAGE_LIMIT = 100000
/**
 * 会话锁按到期时间倒序分页，最早到期的一条在最后一页。
 * 两次查询之间锁数量变化时末页已不是最早一条，宁可不显示时间也不显示错误时间。
 */
async function loadEarliestLock(id: number) {
  const total = locks.value?.total ?? 0
  if (total <= 1)
    return locks.value?.items[0]?.expires_at_display ?? null
  if (total > LOCK_PAGE_LIMIT)
    return null
  try {
    const last = await getGuardLocks({ page: total, pageSize: 1 }, { signal: request.signal })
    return request.isCurrent(id) && last.total === total
      ? last.items[0]?.expires_at_display ?? null
      : null
  }
  catch (cause) {
    request.fail(id, cause)
    return null
  }
}
function openSettings(section?: GuardSettingsSection) {
  dialogSection.value = section
  dialogOpen.value = true
}

const statusTone = computed(() => !config.value?.enabled
  ? 'bg-z-fill-secondary text-z-text-tertiary'
  : config.value.mode === 'observe'
    ? 'bg-z-orange-container text-z-orange-on-container'
    : 'bg-z-green-container text-z-green-on-container')
const statusItems = computed(() => {
  const value = config.value
  if (!value)
    return []
  return [
    {
      section: 'local' as const,
      label: t('guard.layout.local'),
      value: t(`guard.flow.local.${value.localAction}`),
      detail: value.strictTerminalEnabled
        ? t('guard.overview.thresholds', { threshold: value.threshold, strict: value.strictThreshold })
        : t('guard.overview.thresholdNoStrict', { threshold: value.threshold }),
      off: !value.enabled,
    },
    {
      section: 'review' as const,
      label: t('guard.layout.review'),
      value: value.reviewEnabled
        ? t(`guard.flow.scope.${value.scope}`)
        : t('guard.overview.off'),
      detail: value.reviewEnabled
        ? [
            value.reviewRequestMode === 'moderations'
              ? 'Moderations'
              : 'Chat Completions',
            value.reviewModel,
          ].filter(Boolean).join(' · ')
        : '',
      off: !value.reviewEnabled,
    },
    {
      section: 'lock' as const,
      label: t('guard.layout.locks'),
      value: value.conversationLockEnabled
        ? t('guard.overview.on')
        : t('guard.overview.off'),
      detail: value.conversationLockEnabled
        ? t('guard.overview.lockHours', { hours: value.conversationLockTtlHours })
        : '',
      off: !value.conversationLockEnabled,
    },
    {
      section: 'learning' as const,
      label: t('guard.settings.learning'),
      value: value.learningEnabled
        ? t('guard.overview.on')
        : t('guard.overview.off'),
      detail: value.learningEnabled
        ? t('guard.overview.learningOn')
        : '',
      off: !value.learningEnabled,
    },
  ]
})

/**
 * MetricCard 的第一组明细把值紧跟在标签后，第二组整体右对齐。
 * 这里只有一项明细，拆成「左标签＋右数值」两组，让数值贴右侧对齐。
 */
function detailRow(label: string, value: string): MetricCardView['details'] {
  return [
    { label, value: '' },
    { label: '', value },
  ]
}
const metrics = computed<(MetricCardView & { cy?: boolean, help?: string })[]>(() => {
  const summary = records.value?.summary
  const health = records.value?.recordingHealth
  const format = (value: number | null | undefined) => value === null || value === undefined
    ? '—'
    : value.toLocaleString()
  return [
    {
      title: t('guard.summary.recorded'),
      value: format(summary?.recorded),
      valueRaw: summary?.recorded ?? null,
      icon: ScrollText,
      tone: 'info',
      details: detailRow(t('guard.overview.averageReview'), summary?.averageReviewMs == null
        ? '—'
        : `${Math.round(summary.averageReviewMs)} ms`),
    },
    {
      title: t('guard.summary.blocked'),
      value: format(summary?.blocked),
      valueRaw: summary?.blocked ?? null,
      icon: Ban,
      tone: 'danger',
      details: detailRow(t('guard.overview.observedHits'), format(summary?.observedHits)),
    },
    {
      title: t('guard.upstream.cyber_policy'),
      value: format(summary?.cyberPolicy),
      valueRaw: summary?.cyberPolicy ?? null,
      icon: Globe,
      tone: 'danger',
      details: detailRow(t('guard.overview.upstreamTotal'), format(summary?.upstreamRejected)),
      cy: true,
      help: t('guard.overview.cyberHelp'),
    },
    {
      title: t('guard.summary.unavailable'),
      value: format(summary?.unavailable),
      valueRaw: summary?.unavailable ?? null,
      icon: TriangleAlert,
      tone: 'warning',
      details: detailRow(t('guard.summary.coverageError'), format(summary?.coverageError)),
    },
    {
      title: t('guard.summary.missing'),
      value: format(summary?.missing),
      valueRaw: summary?.missing ?? null,
      icon: FileText,
      tone: 'warning',
      help: t('guard.overview.metricsHelp'),
      details: detailRow(t('guard.overview.writeFailures'), health
        ? format(health.writeFailureTotal)
        : '—'),
    },
  ]
})
const queueAlert = computed(() => {
  const health = records.value?.recordingHealth
  return health && (health.droppedTotal || health.writeFailureTotal)
    ? health
    : null
})
const todos = computed(() => {
  const items: { key: string, icon: typeof Lock, tone: string, title: string, detail: string, action: string, to: Parameters<typeof router.push>[0] }[] = []
  if (pending.value) {
    items.push({
      key: 'pending',
      icon: GraduationCap,
      tone: 'bg-z-orange-container text-z-orange-on-container',
      title: t('guard.overview.pending', { count: pending.value }),
      detail: t('guard.overview.pendingHelp'),
      action: t('guard.overview.review'),
      to: '/prompt-guard/learning',
    })
  }
  const profile = topProfile.value
  // 画像已按上游拒绝、阻断降序，第一项为零说明窗口内没有需要关注的 Key。
  if (profile && (profile.upstream_rejections || profile.blocked)) {
    items.push({
      key: 'profile',
      icon: Globe,
      tone: 'bg-z-error-container text-z-error-on-container',
      title: t('guard.overview.topKey', { key: profile.client_key_name || profile.key, count: profile.upstream_rejections }),
      detail: t('guard.overview.topKeyHelp', { cyber: profile.cyber_policy_rejections, blocked: profile.blocked }),
      action: t('guard.overview.viewRecords'),
      to: {
        path: '/prompt-guard/records',
        query: {
          clientKeyId: profile.key,
          protocol: profile.protocol,
          hours: '720',
          ...(profile.cyber_policy_rejections
            ? { upstreamPolicy: 'cyber_policy' }
            : {}),
        },
      },
    })
  }
  if (locks.value?.total) {
    items.push({
      key: 'locks',
      icon: Lock,
      tone: 'bg-z-blue-container text-z-blue-on-container',
      title: t('guard.overview.locks', { count: locks.value.total }),
      detail: earliestLock.value
        ? t('guard.overview.locksHelp', {
            expiresAt: earliestLock.value,
          })
        : t('guard.overview.locksHelpNoTime'),
      action: t('guard.overview.view'),
      to: '/prompt-guard/profiles',
    })
  }
  return items
})
const columns = computed(() => defineTableColumns<GuardRecord>([
  {
    key: 'startedAt',
    label: t('guard.recordTime'),
    kind: 'custom',
    size: 'xl',
  },
  {
    key: 'model',
    label: t('guard.model'),
    kind: 'custom',
    size: '2xl',
  },
  {
    key: 'clientKeyId',
    label: t('guard.key'),
    kind: 'custom',
    size: '2xl',
  },
  {
    key: 'hits',
    label: t('guard.records.hits'),
    kind: 'custom',
    size: '3xl',
  },
  {
    key: 'action',
    label: t('guard.actionLabel'),
    kind: 'custom',
    size: '2xl',
  },
  {
    key: 'open',
    label: '',
    kind: 'actions',
    size: 'xs',
    hideable: false,
  },
]))
function showRecord(record: GuardRecord) {
  selected.value = record
  detailOpen.value = true
}
function onSaved(value: GuardSettings) {
  settings.value = value
}
onMounted(load)
</script>

<template>
  <div class="grid min-w-0 gap-5">
    <Teleport defer :to="GUARD_ACTIONS_TARGET">
      <ZButton :loading="loading" @click="load">
        <template #icon>
          <RefreshCw class="size-4" />
        </template>
        {{ t('common.actions.refresh') }}
      </ZButton>
      <ZButton type="primary" :disabled="!config" @click="openSettings()">
        <template #icon>
          <SlidersHorizontal class="size-4" />
        </template>
        {{ t('guard.settings.title') }}
      </ZButton>
    </Teleport>
    <p v-if="error" role="alert" class="text-z-error-text">
      {{ error }}
    </p>

    <!-- 防护配置：与下方指标卡共用 5 列网格；模块卡打开管理防护并定位到对应分组，关闭的模块只把圆点和文字置灰，卡片底色不变，避免与页面背景混在一起。 -->
    <section v-if="config" :aria-label="t('guard.overview.config')">
      <p class="mb-2 text-z-xs font-emphasis text-z-text-secondary">
        {{ t('guard.overview.config') }}
      </p>
      <div class="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-5">
        <ZCard padding="compact" class="flex min-h-19 items-center gap-3">
          <span class="inline-flex size-9.5 shrink-0 items-center justify-center rounded-z-lg" :class="statusTone">
            <Shield class="size-4.5" aria-hidden="true" />
          </span>
          <span class="min-w-0">
            <b class="block text-z font-heavy" :class="!config.enabled ? 'text-z-text-tertiary' : config.mode === 'observe' ? 'text-z-warning-text' : ''">{{ !config.enabled ? t('guard.overview.disabled') : config.mode === 'observe' ? t('guard.mode.observe') : t('guard.overview.enabled') }}</b>
            <span class="block truncate text-z-xs text-z-text-secondary">{{ !config.enabled ? t('guard.settings.offHint') : config.mode === 'observe' ? t('guard.settings.observeHint') : t('guard.mode.enforce') }}</span>
          </span>
        </ZCard>
        <ZCard
          v-for="item in statusItems"
          :key="item.section"
          as="button"
          type="button"
          padding="compact"
          class="flex min-h-19 cursor-pointer flex-col justify-center gap-1 text-left transition-shadow hover:ring-2 hover:ring-z-primary/20"
          @click="openSettings(item.section)"
        >
          <span class="flex items-center gap-1.5 text-z-xs font-emphasis text-z-text-secondary">
            <i class="size-1.75 shrink-0 rounded-full" :class="item.off ? 'bg-z-text-quaternary' : 'bg-z-success-text'" aria-hidden="true" />
            {{ item.label }}
            <ChevronRight class="ml-auto size-3.5 text-z-text-tertiary" aria-hidden="true" />
          </span>
          <b class="truncate text-z-sm font-emphasis" :class="item.off ? 'text-z-text-tertiary' : 'text-z-text'">{{ item.value }}</b>
          <span v-if="item.detail" class="truncate text-z-xs text-z-text-secondary">{{ item.detail }}</span>
        </ZCard>
      </div>
    </section>

    <div>
      <p class="mb-2 text-z-xs font-emphasis text-z-text-secondary">
        {{ t('guard.overview.last24h') }}
      </p>
      <div class="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-5">
        <template v-for="metric in metrics" :key="metric.title">
          <RouterLink v-if="metric.cy" :to="{ path: '/prompt-guard/records', query: { upstreamPolicy: 'cyber_policy' } }" class="block rounded-z-xl focus-visible:outline-2 focus-visible:outline-z-primary">
            <MetricCard :metric="metric">
              <template v-if="metric.help" #title-suffix>
                <!-- 说明气泡在可点击卡片内，阻止点击冒泡成跳转。 -->
                <span @click.prevent.stop><GuardHelp :label="metric.title" :text="metric.help" /></span>
              </template>
            </MetricCard>
          </RouterLink>
          <MetricCard v-else :metric="metric">
            <template v-if="metric.help" #title-suffix>
              <GuardHelp :label="metric.title" :text="metric.help" />
            </template>
          </MetricCard>
        </template>
      </div>
    </div>
    <p v-if="queueAlert" role="status" class="rounded-z-lg bg-z-orange-container px-4 py-2.5 text-z-sm text-z-orange-on-container">
      {{ t('guard.queueHealth', queueAlert) }}
    </p>

    <div class="grid min-w-0 items-start gap-5 xl:grid-cols-[1fr_1.15fr]">
      <ZCard>
        <template #title>
          <span class="flex items-center gap-1">{{ t('guard.overview.todo') }}<GuardHelp :label="t('guard.overview.todo')" :text="t('guard.overview.todoHelp')" /></span>
        </template>
        <ul v-if="todos.length" class="grid">
          <li v-for="item in todos" :key="item.key" class="flex items-center gap-3.5 border-b border-z-border py-3.5 last:border-b-0 last:pb-0.5">
            <span class="inline-flex size-8.5 shrink-0 items-center justify-center rounded-z-lg" :class="item.tone">
              <component :is="item.icon" class="size-4" aria-hidden="true" />
            </span>
            <span class="min-w-0 flex-1">
              <b class="block truncate font-emphasis">{{ item.title }}</b>
              <span class="block truncate text-z-xs text-z-text-tertiary">{{ item.detail }}</span>
            </span>
            <ZButton size="small" @click="router.push(item.to)">
              {{ item.action }}
            </ZButton>
          </li>
        </ul>
        <p v-else-if="!loading" class="py-6 text-center text-z-sm text-z-text-tertiary">
          {{ todoIncomplete ? t('guard.overview.todoUnknown') : t('guard.overview.todoEmpty') }}
        </p>
        <p v-if="todos.length && todoIncomplete" role="status" class="mt-3 text-z-xs text-z-warning-text">
          {{ t('guard.overview.todoUnknown') }}
        </p>
      </ZCard>
      <Evaluation :rules="rules" />
    </div>

    <ZCard :title="t('guard.overview.recent')">
      <template #actions>
        <ZButton size="small" @click="router.push('/prompt-guard/records')">
          <template #icon>
            <ArrowRight class="size-4" />
          </template>
          {{ t('guard.overview.allRecords') }}
        </ZButton>
      </template>
      <ZTable :columns="columns" :data="records?.items ?? []" :loading="loading" :empty-text="t('integration.empty')">
        <template #startedAt="{ row }">
          <span class="font-mono">{{ row.startedAtDisplay ?? '—' }}</span>
        </template>
        <template #model="{ row }">
          <span class="block truncate font-mono" :title="row.model ?? undefined">{{ row.model ?? '—' }}</span><span class="text-z-xs text-z-text-secondary">{{ protocolLabel(row.protocol) }}</span>
        </template>
        <template #clientKeyId="{ row }">
          <GuardKeyCell :id="row.clientKeyId" :name="row.clientKeyName" />
        </template>
        <template #hits="{ row }">
          <GuardHitCell :assessment="row.assessment" :rules="rules" />
        </template>
        <template #action="{ row }">
          <GuardActionCell :assessment="row.assessment" />
        </template>
        <template #open="{ row }">
          <ZIconButton :aria-label="t('guard.details')" variant="link" @click="showRecord(row)">
            <ChevronRight class="size-4" />
          </ZIconButton>
        </template>
      </ZTable>
    </ZCard>

    <GuardRecordDetail v-model="detailOpen" :record="selected" :rules="rules" />
    <GuardSettingsDialog v-model="dialogOpen" :section="dialogSection" @saved="onSaved" />
  </div>
</template>

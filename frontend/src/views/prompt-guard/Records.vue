<script setup lang="ts">
import type { GuardPage, GuardRecord, GuardSettings } from '@/api/modules/claude'
import { defineTableColumns, useTableColumns, ZButton, ZCard, ZIconButton, ZInput, ZPagination, ZSelect, ZTable, ZTableColumnSettings } from '@codex-proxy/ui'
import { ChevronRight, ChevronUp, RefreshCw, RotateCcw, Search, SlidersHorizontal } from '@lucide/vue'
import { computed, ref, shallowRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import { getGuardRecords, getGuardSettings } from '@/api/modules/claude'
import ProviderFilter from '@/components/ProviderFilter.vue'
import { useRequestState } from '@/composables/useRequestState'
import { GUARD_ACTIONS_TARGET } from './actions'
import { useGuardCategoryCatalog } from './category'
import GuardActionCell from './components/GuardActionCell.vue'
import GuardHelp from './components/GuardHelp.vue'
import GuardHitCell from './components/GuardHitCell.vue'
import GuardKeyCell from './components/GuardKeyCell.vue'
import GuardRecordDetail from './components/GuardRecordDetail.vue'
import { UPSTREAM_POLICY_CODES, useGuardDisplay } from './display'

const { t, te } = useI18n({ useScope: 'global' })
const route = useRoute()
const router = useRouter()
const { protocolLabel, upstream } = useGuardDisplay()
const query = useRequestState()
const { loading, error } = query
const data = shallowRef<GuardPage | null>(null)
const settings = shallowRef<GuardSettings | null>(null)
const selected = shallowRef<GuardRecord | null>(null)
const showDetail = ref(false)
const requestId = ref('')
const protocol = ref('')
const action = ref('')
const upstreamPolicy = ref('')
const hours = ref('24')
const category = ref('')
const model = ref('')
const keyId = ref('')
const mode = ref('')
const policyVersion = ref('')
const reviewResult = ref('')
const origin = ref('')
const minScore = ref('')
const maxScore = ref('')
const advancedOpen = ref(false)
/** 已提交到地址栏的高级条件数，收起筛选区后仍在按钮上提示；未点查询的草稿不计入。 */
const advancedCount = computed(() => [
  'model',
  'category',
  'clientKeyId',
  'mode',
  'policyVersion',
  'reviewResult',
  'origin',
  'minScore',
  'maxScore',
].filter(key => route.query[key]).length)
const pageSize = computed(() => Number(route.query.pageSize) || 25)
const range = shallowRef<{ start: string, end: string } | null>(null)
const policyModes = computed(() => ['', 'observe', 'enforce'].map(value => ({
  value,
  label: value
    ? t(`guard.mode.${value}`)
    : t('common.status.all'),
})))
const actions = computed(() => [
  '',
  'allow',
  'warn',
  'block',
  'coverage_error',
  'unavailable',
  'cancelled',
  'disabled',
  'missing',
].map(value => ({
  value,
  label: value
    ? t(`guard.action.${value}`)
    : t('guard.records.allActions'),
})))
const upstreamOptions = computed(() => [
  {
    value: '',
    label: t('guard.records.upstreamAny'),
  },
  {
    value: 'any',
    label: t('guard.records.upstreamAll'),
    description: 'any',
  },
  ...UPSTREAM_POLICY_CODES.map(code => ({ value: code, label: upstream(code).label, description: code })),
])
const { catalog, error: catalogError, options: categoryCatalog } = useGuardCategoryCatalog()
const rules = computed(() => new Map(catalog.value?.rules.map(rule => [rule.id, rule]) ?? []))
const categoryOptions = computed(() => [
  {
    value: '',
    label: t('guard.layout.allCategories'),
  },
  ...categoryCatalog.value,
])
const periods = computed(() => ['24', '168', '720'].map(value => ({
  value,
  label: t('guard.hours', { hours: value }),
})))
const columns = computed(() => defineTableColumns<GuardRecord>([
  {
    key: 'startedAt',
    label: t('guard.recordTime'),
    kind: 'custom',
    size: 'xl',
    fixedWidth: true,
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
    key: 'score',
    label: t('guard.decisionScore'),
    kind: 'numeric',
    size: 'md',
    fixedWidth: true,
  },
  {
    key: 'review',
    label: t('guard.reviewScore'),
    kind: 'custom',
    size: 'lg',
    fixedWidth: true,
  },
  {
    key: 'requestId',
    label: t('guard.requestId'),
    kind: 'mono',
    size: '2xl',
    defaultHidden: true,
  },
  {
    key: 'outcome',
    label: t('guard.records.outcome'),
    kind: 'custom',
    size: 'md',
    fixedWidth: true,
    defaultHidden: true,
  },
  {
    key: 'totalMs',
    label: t('guard.records.reviewMs'),
    kind: 'numeric',
    size: 'md',
    fixedWidth: true,
    defaultHidden: true,
  },
  {
    key: 'policyVersion',
    label: t('guard.policyVersion'),
    kind: 'custom',
    size: 'xl',
    fixedWidth: true,
    defaultHidden: true,
  },
  {
    key: 'open',
    label: '',
    kind: 'actions',
    size: 'xs',
    hideable: false,
  },
]))
const { visibleColumns, columnOptions, setColumnVisible, setColumnOrder, resetColumns } = useTableColumns(columns, 'prompt-guard-records')
const stripe = computed(() => {
  const summary = data.value?.summary
  if (!summary)
    return []
  return [
    { key: 'recorded', value: summary.recorded },
    { key: 'blocked', value: summary.blocked, tone: 'text-z-error-text' },
    {
      key: 'upstreamRejected',
      value: summary.upstreamRejected,
      tone: 'text-z-info-text',
      filter: 'any',
    },
    {
      key: 'cyberPolicy',
      value: summary.cyberPolicy,
      tone: 'text-z-error-text',
      filter: 'cyber_policy',
    },
    { key: 'observedHits', value: summary.observedHits },
    { key: 'unavailable', value: summary.unavailable },
    { key: 'coverageError', value: summary.coverageError },
    { key: 'missing', value: summary.missing, tone: 'text-z-warning-text' },
  ]
})
const queueAlert = computed(() => {
  const health = data.value?.recordingHealth
  return health && (health.droppedTotal || health.writeFailureTotal)
    ? health
    : null
})
function reviewScore(record: GuardRecord) {
  const review = record.assessment?.review
  if (!review)
    return t('guard.notReviewed')
  return review.confidenceBps === null
    ? t('guard.inconclusive')
    : `${review.confidenceBps / 100}% / ${review.thresholdBps / 100}%`
}
function outcomeLabel(outcome: string) {
  return te(`guard.outcome.${outcome}`)
    ? t(`guard.outcome.${outcome}`)
    : outcome
}
async function load() {
  const id = query.start()
  data.value = null
  try {
    const end = typeof route.query.end === 'string'
      ? route.query.end
      : new Date().toISOString()
    const start = typeof route.query.start === 'string'
      ? route.query.start
      : new Date(Date.parse(end) - Number(hours.value) * 3600000).toISOString()
    range.value = { start, end }
    const [page, config] = await Promise.allSettled([
      getGuardRecords({
        start,
        end,
        page: Number(route.query.page) || 1,
        pageSize: pageSize.value,
        requestId: requestId.value || undefined,
        protocol: protocol.value || undefined,
        action: action.value || undefined,
        upstreamPolicy: upstreamPolicy.value || undefined,
        category: category.value || undefined,
        model: model.value || undefined,
        clientKeyId: keyId.value || undefined,
        mode: mode.value || undefined,
        policyVersion: policyVersion.value || undefined,
        reviewResult: reviewResult.value || undefined,
        origin: origin.value || undefined,
        minScore: minScore.value
          ? Number(minScore.value)
          : undefined,
        maxScore: maxScore.value
          ? Number(maxScore.value)
          : undefined,
      }, { signal: query.signal }),
      getGuardSettings({ signal: query.signal }),
    ])
    if (!query.isCurrent(id))
      return
    data.value = page.status === 'fulfilled'
      ? page.value
      : null
    if (page.status === 'fulfilled') {
      const last = Math.max(1, Math.ceil(page.value.summary.total / page.value.pageSize))
      if (page.value.page > last)
        paginate(last)
    }
    settings.value = config.status === 'fulfilled'
      ? config.value
      : null
    for (const result of [page, config]) {
      if (result.status === 'rejected')
        query.fail(id, result.reason)
    }
  }
  catch (cause) { query.fail(id, cause) }
  finally { query.finish(id) }
}
function filter() {
  const end = new Date().toISOString()
  const start = new Date(Date.parse(end) - Number(hours.value) * 3600000).toISOString()
  const next = {
    requestId: requestId.value || undefined,
    protocol: protocol.value || undefined,
    action: action.value || undefined,
    upstreamPolicy: upstreamPolicy.value || undefined,
    category: category.value || undefined,
    model: model.value || undefined,
    clientKeyId: keyId.value || undefined,
    hours: hours.value,
    page: '1',
    pageSize: String(pageSize.value),
    start,
    end,
    mode: mode.value || undefined,
    policyVersion: policyVersion.value || undefined,
    reviewResult: reviewResult.value || undefined,
    origin: origin.value || undefined,
    minScore: minScore.value || undefined,
    maxScore: maxScore.value || undefined,
  }
  // 相同筛选显式刷新，路由变化由 watch 统一加载，避免一次操作发两组请求。
  if (router.resolve({ query: next }).fullPath === route.fullPath)
    void load()
  else void router.replace({ query: next })
}
function reset() {
  for (const field of [
    requestId,
    protocol,
    action,
    upstreamPolicy,
    category,
    model,
    keyId,
    mode,
    policyVersion,
    reviewResult,
    origin,
    minScore,
    maxScore,
  ]) field.value = ''
  hours.value = '24'
  filter()
}
function filterUpstream(value: string) {
  upstreamPolicy.value = value
  filter()
}
function paginate(page: number, size = pageSize.value) {
  if (!range.value)
    return
  // 翻页和调整页容量沿用已提交的筛选与时间快照，不混入尚未查询的表单值。
  void router.replace({
    query: {
      ...route.query,
      ...range.value,
      page: String(page),
      pageSize: String(size),
    },
  })
}
function showRecord(record: GuardRecord) {
  selected.value = record
  showDetail.value = true
}
watch(() => route.query, () => {
  requestId.value = String(route.query.requestId ?? '')
  protocol.value = String(route.query.protocol ?? '')
  action.value = String(route.query.action ?? '')
  upstreamPolicy.value = String(route.query.upstreamPolicy ?? '')
  hours.value = String(route.query.hours ?? '24')
  category.value = String(route.query.category ?? '')
  model.value = String(route.query.model ?? '')
  keyId.value = String(route.query.clientKeyId ?? '')
  mode.value = String(route.query.mode ?? '')
  policyVersion.value = String(route.query.policyVersion ?? '')
  reviewResult.value = String(route.query.reviewResult ?? '')
  origin.value = String(route.query.origin ?? '')
  minScore.value = String(route.query.minScore ?? '')
  maxScore.value = String(route.query.maxScore ?? '')
  if (advancedCount.value)
    advancedOpen.value = true
  void load()
}, { immediate: true })
</script>

<template>
  <div class="grid min-w-0 gap-5">
    <Teleport defer :to="GUARD_ACTIONS_TARGET">
      <ZButton :loading="loading" @click="filter()">
        <template #icon>
          <RefreshCw class="size-4" />
        </template>
        {{ t('common.actions.refresh') }}
      </ZButton>
    </Teleport>
    <form class="grid gap-3" @submit.prevent="filter()">
      <div class="flex min-w-0 flex-wrap items-center gap-3">
        <ProviderFilter v-model="protocol" @update:model-value="filter()" />
        <ZSelect v-model="hours" :options="periods" :aria-label="t('guard.time')" class="w-36" @update:model-value="filter()" />
        <ZSelect v-model="action" :options="actions" :aria-label="t('guard.actionLabel')" class="w-36" @update:model-value="filter()" />
        <ZSelect v-model="upstreamPolicy" :options="upstreamOptions" :aria-label="t('guard.records.upstream')" class="w-44" @update:model-value="filter()" />
        <ZInput v-model="requestId" :placeholder="t('guard.requestId')" :title="t('guard.records.requestIdHelp')" :aria-label="t('guard.requestId')" class="min-w-40 flex-1" />
        <ZButton type="primary" :loading="loading" @click="filter()">
          <template #icon>
            <Search class="size-4" />
          </template>
          {{ t('guard.layout.query') }}
        </ZButton>
        <ZButton :disabled="loading" @click="reset()">
          <template #icon>
            <RotateCcw class="size-4" />
          </template>
          {{ t('common.actions.reset') }}
        </ZButton>
        <!-- 展开时用浅色主色态，收起后用条件数提示仍有高级条件生效。 -->
        <ZButton :type="advancedOpen ? 'primary' : 'default'" :variant="advancedOpen ? 'plain' : 'solid'" :aria-expanded="advancedOpen" @click="advancedOpen = !advancedOpen">
          <template #icon>
            <ChevronUp v-if="advancedOpen" class="size-4" />
            <SlidersHorizontal v-else class="size-4" />
          </template>
          {{ advancedOpen ? t('guard.layout.lessFilters') : t('guard.layout.moreFilters') }}
          <span v-if="advancedCount" class="ml-1 inline-flex min-w-5 items-center justify-center rounded-full bg-z-primary px-1.5 font-mono text-z-xs leading-5 text-white">{{ advancedCount }}</span>
        </ZButton>
      </div>
      <!-- 高级筛选修改后需点击查询或回车才会提交；各项按内容给宽度，宽屏一行放下。 -->
      <div v-show="advancedOpen" class="flex min-w-0 flex-wrap items-end gap-3">
        <div class="grid w-56 gap-1.5">
          <span class="text-z-sm text-z-text-secondary">{{ t('guard.model') }}</span><ZInput v-model="model" :aria-label="t('guard.model')" />
        </div>
        <div class="grid w-48 gap-1.5">
          <span class="text-z-sm text-z-text-secondary">{{ t('guard.category') }}</span><ZSelect v-if="categoryCatalog.length" v-model="category" filterable :options="categoryOptions" :aria-label="t('guard.category')" /><ZInput v-else v-model="category" :aria-label="t('guard.category')" />
        </div>
        <div class="grid w-72 gap-1.5">
          <span class="text-z-sm text-z-text-secondary">{{ t('guard.keyId') }}</span><ZInput v-model="keyId" :aria-label="t('guard.keyId')" />
        </div>
        <div class="grid w-36 gap-1.5">
          <span class="text-z-sm text-z-text-secondary">{{ t('guard.modeLabel') }}</span><ZSelect v-model="mode" :options="policyModes" :aria-label="t('guard.modeLabel')" />
        </div>
        <div class="grid w-44 gap-1.5">
          <span class="text-z-sm text-z-text-secondary">{{ t('guard.policyVersion') }}</span><ZInput v-model="policyVersion" :aria-label="t('guard.policyVersion')" />
        </div>
        <div class="grid w-36 gap-1.5">
          <span class="text-z-sm text-z-text-secondary">{{ t('guard.reviewResult') }}</span><ZInput v-model="reviewResult" :aria-label="t('guard.reviewResult')" />
        </div>
        <div class="grid w-36 gap-1.5">
          <span class="text-z-sm text-z-text-secondary">{{ t('guard.originFilter') }}</span><ZInput v-model="origin" :aria-label="t('guard.originFilter')" />
        </div>
        <div class="grid gap-1.5">
          <span class="text-z-sm text-z-text-secondary">{{ t('guard.decisionScore') }}</span>
          <span class="flex items-center gap-1.5">
            <ZInput v-model="minScore" type="number" min="0" :placeholder="t('guard.layout.scoreMin')" :aria-label="t('guard.minScore')" class="w-24" />
            <span class="text-z-text-tertiary">–</span>
            <ZInput v-model="maxScore" type="number" min="0" :placeholder="t('guard.layout.scoreMax')" :aria-label="t('guard.maxScore')" class="w-24" />
          </span>
        </div>
      </div>
    </form>
    <p v-if="error || catalogError" role="alert" class="text-z-error-text">
      {{ error || catalogError }}
    </p>
    <ZCard v-if="data" padding="compact">
      <div class="flex min-w-0 flex-wrap items-baseline gap-x-6 gap-y-2 px-2">
        <component
          :is="item.filter ? 'button' : 'span'"
          v-for="item in stripe"
          :key="item.key"
          :type="item.filter ? 'button' : undefined"
          class="inline-flex items-baseline gap-2"
          :class="item.filter ? 'cursor-pointer hover:underline' : ''"
          @click="item.filter && filterUpstream(item.filter)"
        >
          <span class="text-z-xs text-z-text-secondary">{{ t(`guard.summary.${item.key}`) }}</span>
          <b class="font-mono text-z-lg font-heavy tabular-nums" :class="item.tone">{{ item.value.toLocaleString() }}</b>
        </component>
        <span class="ml-auto inline-flex items-baseline gap-2">
          <span class="text-z-xs text-z-text-secondary">{{ t('guard.overview.averageReview') }}</span>
          <b class="font-mono text-z-lg font-heavy tabular-nums">{{ data.summary.averageReviewMs === null ? '—' : `${Math.round(data.summary.averageReviewMs)} ms` }}</b>
        </span>
      </div>
    </ZCard>
    <p v-if="queueAlert" role="status" class="rounded-z-lg bg-z-orange-container px-4 py-2.5 text-z-sm text-z-orange-on-container">
      {{ t('guard.queueHealth', queueAlert) }}
    </p>
    <ZCard>
      <template #title>
        <span class="flex items-center gap-1">{{ t('guard.lists.records') }}<GuardHelp :label="t('guard.lists.records')" :text="t('guard.records.help', { days: settings?.retentionDays ?? '—' })" /></span>
      </template>
      <template #actions>
        <ZTableColumnSettings :options="columnOptions" @change="setColumnVisible" @reorder="setColumnOrder" @reset="resetColumns" />
      </template>
      <ZTable :key="String(route.query.protocol ?? '')" :columns="visibleColumns" :data="data?.items ?? []" :loading="loading" :empty-text="error || t('integration.empty')">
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
        <template #score="{ row }">
          {{ row.assessment?.decisionScore ?? '—' }}
        </template>
        <template #review="{ row }">
          {{ reviewScore(row) }}
        </template>
        <template #outcome="{ row }">
          {{ outcomeLabel(row.outcome) }}
        </template>
        <template #totalMs="{ row }">
          {{ row.assessment?.totalMs ?? '—' }}
        </template>
        <template #policyVersion="{ row }">
          <span class="block truncate font-mono text-z-xs" :title="row.assessment?.policyVersion">{{ row.assessment?.policyVersion ?? '—' }}</span>
        </template>
        <template #open="{ row }">
          <ZIconButton :aria-label="t('guard.details')" variant="link" @click="showRecord(row)">
            <ChevronRight class="size-4" />
          </ZIconButton>
        </template>
      </ZTable>
      <ZPagination v-if="data" :current-page="data.page" :page-size="data.pageSize" :total="data.summary.total" :page-sizes="[25, 50, 100]" :disabled="loading" @current-change="paginate($event)" @size-change="paginate(1, $event)" />
    </ZCard>
    <GuardRecordDetail v-model="showDetail" :record="selected" :rules="rules" />
  </div>
</template>

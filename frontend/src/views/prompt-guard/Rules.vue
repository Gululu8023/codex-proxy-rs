<script setup lang="ts">
import type { GuardPolicy } from '@/api/modules/claude'
import { defineTableColumns, ZButton, ZCard, ZConfirmDialog, ZDialog, ZIconButton, ZInput, ZPagination, ZSelect, ZSwitch, ZTable, ZTag } from '@codex-proxy/ui'
import { RefreshCw, Save, Undo2 } from '@lucide/vue'
import { computed, onMounted, ref, shallowRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { onBeforeRouteLeave } from 'vue-router'
import { getGuardPolicy } from '@/api/modules/claude'
import { useRequestState } from '@/composables/useRequestState'
import { GUARD_ACTIONS_TARGET } from './actions'
import { useRuleCategoryLabel } from './category'
import GuardHelp from './components/GuardHelp.vue'
import { useGuardDisplay } from './display'
import ruleExamples from './ruleExamples.json'
import { useGuardConfirm } from './useGuardConfirm'
import { useGuardSettingsDraft } from './useGuardSettingsDraft'

type Rule = GuardPolicy['rules'][number]

const { t } = useI18n({ useScope: 'global' })
const { confirmOpen, confirmDescription, askConfirm, finishConfirm } = useGuardConfirm()
const categoryLabel = useRuleCategoryLabel()
const { ruleName, ruleSummary } = useGuardDisplay()
const settings = useGuardSettingsDraft()
const { draft, dirty, conflict, serverSettings, saving, saveError, comparison } = settings
const policyRequest = useRequestState()
const policy = shallowRef<GuardPolicy | null>(null)
const loading = computed(() => settings.loading.value || policyRequest.loading.value)
const error = computed(() => settings.error.value || policyRequest.error.value || saveError.value)
const examples = ruleExamples as Record<string, string[]>
const search = ref('')
const category = ref('')
const ruleState = ref('')
const source = ref('')
const page = ref(1)
const pageSize = ref(25)
const selectedRuleId = ref('')
const detailOpen = ref(false)
const selectedRule = computed(() => policy.value?.rules.find(rule => rule.id === selectedRuleId.value))
const config = computed(() => draft.value?.config)
const categories = computed(() => [
  {
    value: '',
    label: t('guard.layout.allCategories'),
  },
  ...[
    ...new Set(policy.value?.rules.map(rule => rule.category) ?? []),
  ].sort().map(value => ({
    value,
    label: categoryLabel(value),
    description: value,
  })),
])
const states = computed(() => ['', 'enabled', 'disabled'].map(value => ({
  value,
  label: value
    ? t(`guard.layout.${value}`)
    : t('common.status.all'),
})))
const sources = computed(() => ['', 'builtin', 'custom'].map(value => ({
  value,
  label: value
    ? t(`guard.layout.${value}`)
    : t('guard.layout.allSources'),
})))
function isEnabled(id: string) {
  return !config.value?.disabledRules.includes(id)
}
function purpose(rule: Rule) {
  return rule.signalOnly
    ? t('guard.signalOnly')
    : rule.observationOnly
      ? t('guard.observationOnly')
      : t('guard.candidate')
}
// 搜索同时覆盖当前语言的名称、ID、类别名和匹配表达式。
const rows = computed(() => {
  const keyword = search.value.trim().toLowerCase()
  return policy.value?.rules.filter(rule =>
    `${ruleName(rule.id, rule)} ${rule.id} ${rule.category} ${categoryLabel(rule.category)} ${rule.pattern}`.toLowerCase().includes(keyword)
    && (!category.value || rule.category === category.value)
    && (!source.value || rule.source === source.value)
    && (!ruleState.value || isEnabled(rule.id) === (ruleState.value === 'enabled')),
  ) ?? []
})
// 分页只改变可见行；所有页面仍编辑同一份规则草稿，并由同一个配置版本统一保存。
const visibleRows = computed(() => rows.value.slice((page.value - 1) * pageSize.value, page.value * pageSize.value))
watch([
  search,
  category,
  source,
  ruleState,
  pageSize,
], () => { page.value = 1 })
watch(() => rows.value.length, (count) => {
  page.value = Math.min(page.value, Math.max(1, Math.ceil(count / pageSize.value)))
})
const columns = computed(() => defineTableColumns<Rule>([
  {
    key: 'id',
    label: t('guard.ruleName'),
    kind: 'custom',
    size: '3xl',
  },
  {
    key: 'category',
    label: t('guard.category'),
    kind: 'custom',
    size: 'lg',
    fixedWidth: true,
  },
  {
    key: 'source',
    label: t('guard.rules.colSource'),
    kind: 'custom',
    size: 'sm',
    fixedWidth: true,
  },
  {
    key: 'weight',
    label: t('guard.rules.colWeight'),
    kind: 'numeric',
    size: 'sm',
    fixedWidth: true,
  },
  {
    key: 'purpose',
    label: t('guard.purpose'),
    kind: 'custom',
    size: 'xl',
    fixedWidth: true,
  },
  {
    key: 'enabled',
    label: t('guard.rules.colEnabled'),
    kind: 'custom',
    size: 'sm',
    fixedWidth: true,
    align: 'center',
  },
]))
/** 命中后果只写能由规则属性和当前配置推出的句子。 */
const consequences = computed(() => {
  const rule = selectedRule.value
  const value = config.value
  if (!rule || !value)
    return []
  const lines: string[] = []
  // 严格分只由参与决策的命中累计：仅观察类别和纯信号规则即使带严格标记也不会终止请求。
  if (rule.localTermination && !rule.observationOnly && !rule.signalOnly && value.strictTerminalEnabled)
    lines.push(t('guard.rules.strictConsequence', { threshold: value.strictThreshold }))
  if (rule.signalOnly) {
    lines.push(t('guard.rules.signalConsequence'))
  }
  else if (rule.observationOnly) {
    lines.push(t('guard.rules.observeConsequence'))
  }
  else {
    lines.push(t('guard.rules.decisionConsequence', {
      threshold: value.threshold,
      action: t(`guard.flow.local.${value.localAction}`),
    }))
  }
  return lines
})
function setRule(id: string, enabled: boolean) {
  if (!config.value)
    return
  config.value.disabledRules = enabled
    ? config.value.disabledRules.filter(value => value !== id)
    : [
        ...new Set([...config.value.disabledRules, id]),
      ]
}
async function loadPolicy() {
  const id = policyRequest.start()
  try {
    const value = await getGuardPolicy({ signal: policyRequest.signal })
    if (policyRequest.isCurrent(id))
      policy.value = value
  }
  catch (cause) { policyRequest.fail(id, cause) }
  finally { policyRequest.finish(id) }
}
async function load() {
  await Promise.all([
    settings.load(),
    loadPolicy(),
  ])
}
async function reload() {
  if (!dirty.value || await askConfirm(t('integration.discardDraft')))
    await load()
}
async function save() {
  if (await settings.save())
    await loadPolicy()
}
function openRule(id: string) {
  selectedRuleId.value = id
  detailOpen.value = true
}
onBeforeRouteLeave(async () => !dirty.value || await askConfirm(t('integration.leaveDraft')))
onMounted(load)
</script>

<template>
  <div class="grid min-w-0 gap-5">
    <!-- 页面级操作放到页签行右侧：刷新在前，保存规则在后。 -->
    <Teleport defer :to="GUARD_ACTIONS_TARGET">
      <ZTag v-if="dirty" type="warning">
        {{ t('guard.settings.unsaved') }}
      </ZTag>
      <ZIconButton v-if="dirty" :aria-label="t('guard.layout.undoChanges')" variant="solid" :disabled="loading || saving" @click="settings.undo">
        <Undo2 class="size-4" />
      </ZIconButton>
      <ZButton :loading="loading" :disabled="saving" @click="reload">
        <template #icon>
          <RefreshCw class="size-4" />
        </template>
        {{ t('common.actions.refresh') }}
      </ZButton>
      <ZButton type="primary" :loading="saving" :disabled="!dirty || loading || conflict" @click="save">
        <template #icon>
          <Save class="size-4" />
        </template>
        {{ t('guard.layout.saveRules') }}
      </ZButton>
    </Teleport>
    <div class="flex min-w-0 flex-wrap items-center gap-3">
      <ZInput v-model="search" :placeholder="t('guard.rules.search')" :aria-label="t('guard.rules.search')" class="w-80 max-w-full" />
      <ZSelect v-model="category" filterable :options="categories" :aria-label="t('guard.category')" class="w-40" />
      <ZSelect v-model="source" :options="sources" :aria-label="t('guard.layout.ruleSource')" class="w-36" />
      <ZSelect v-model="ruleState" :options="states" :aria-label="t('guard.flow.ruleEnabled')" class="w-36" />
      <span v-if="config" class="ml-auto flex items-center gap-3 text-z-sm text-z-text-secondary">
        {{ config.strictTerminalEnabled ? t('guard.rules.thresholds', { threshold: config.threshold, strict: config.strictThreshold }) : t('guard.rules.thresholdNoStrict', { threshold: config.threshold }) }}
        <ZTag type="warning" class="inline-flex items-center gap-1">{{ t('guard.rules.shared') }}<GuardHelp :label="t('guard.rules.shared')" :text="t('guard.rules.sharedHelp')" /></ZTag>
      </span>
    </div>
    <p v-if="error" role="alert" class="text-z-error-text">
      {{ error }}
    </p>
    <ZCard v-if="conflict" :title="t('integration.compare')">
      <p role="alert" class="mb-3 text-z-warning-text">
        {{ t('integration.conflict') }}
      </p>
      <ZButton :loading="loading" @click="settings.compare">
        {{ t('integration.compare') }}
      </ZButton>
      <div v-if="serverSettings && draft" class="mt-3 grid gap-3 sm:grid-cols-2">
        <div><p>{{ t('integration.localDraft') }}</p><pre class="whitespace-pre-wrap break-all text-z-xs">{{ comparison(draft) }}</pre></div>
        <div><p>{{ t('integration.serverVersion', { revision: serverSettings.configRevision }) }}</p><pre class="whitespace-pre-wrap break-all text-z-xs">{{ comparison(serverSettings) }}</pre></div>
      </div>
    </ZCard>
    <!-- 表格卡片需要标题：有标题时 ZCard 才是纵向 flex，表格与分页的布局和其他列表页一致。 -->
    <ZCard>
      <template #title>
        <span class="flex items-center gap-1">{{ t('guard.lists.rules') }}<GuardHelp v-if="policy" :label="t('guard.policyVersion')" :text="`${policy.policyVersion} / ${policy.rulesVersion} / ${policy.normalizationVersion}`" /></span>
      </template>
      <ZTable :columns="columns" :data="visibleRows" :loading="loading" :empty-text="t('integration.empty')">
        <template #id="{ row }">
          <button type="button" class="block min-w-0 cursor-pointer text-left" @click="openRule(row.id)">
            <span v-if="ruleName(row.id, row) !== row.id" class="block truncate font-emphasis text-z-primary-text hover:underline">{{ ruleName(row.id, row) }}</span>
            <span class="block truncate font-mono" :class="ruleName(row.id, row) !== row.id ? 'text-z-xs text-z-text-tertiary' : 'text-z-primary-text hover:underline'">{{ row.id }}</span>
          </button>
        </template>
        <template #category="{ row }">
          <span :title="row.category">{{ categoryLabel(row.category) }}</span>
        </template>
        <template #source="{ row }">
          <ZTag v-if="row.source === 'custom'" size="small" type="primary">
            {{ t('guard.layout.custom') }}
          </ZTag>
          <span v-else class="text-z-text-tertiary">{{ t('guard.layout.builtin') }}</span>
        </template>
        <template #purpose="{ row }">
          <span class="inline-flex items-center gap-1.5">{{ purpose(row) }}<ZTag v-if="row.localTermination" size="small" type="danger">{{ t('guard.rules.strict') }}</ZTag></span>
        </template>
        <template #enabled="{ row }">
          <ZSwitch :model-value="isEnabled(row.id)" :disabled="saving || loading" :aria-label="row.id" @update:model-value="setRule(row.id, $event)" />
        </template>
      </ZTable>
      <ZPagination :current-page="page" :page-size="pageSize" :total="rows.length" :page-sizes="[25, 50, 100]" :disabled="loading" @current-change="page = $event" @size-change="pageSize = $event" />
    </ZCard>
    <ZDialog v-model="detailOpen" :title="selectedRule ? ruleName(selectedRule.id, selectedRule) : ''" width="48rem">
      <div v-if="selectedRule" class="space-y-5">
        <p class="-mt-3 break-all font-mono text-z-xs text-z-text-tertiary">
          {{ selectedRule.id }}
        </p>
        <div class="flex flex-wrap gap-2">
          <ZTag size="small">
            {{ categoryLabel(selectedRule.category) }}
          </ZTag>
          <ZTag size="small" :type="selectedRule.source === 'custom' ? 'primary' : 'default'">
            {{ t(`guard.layout.${selectedRule.source}`) }}
          </ZTag>
          <ZTag v-if="selectedRule.localTermination" size="small" type="danger">
            {{ t('guard.flow.strictRule') }}
          </ZTag>
          <ZTag size="small">
            {{ purpose(selectedRule) }}
          </ZTag>
          <ZTag v-if="selectedRule.intentRequired" size="small">
            {{ t('guard.intentRequired') }}
          </ZTag>
          <ZTag size="small">
            {{ t('guard.weight') }} {{ selectedRule.weight }}
          </ZTag>
          <ZTag size="small" :type="isEnabled(selectedRule.id) ? 'success' : 'default'">
            {{ isEnabled(selectedRule.id) ? t('guard.layout.enabled') : t('guard.layout.disabled') }}
          </ZTag>
        </div>
        <section v-if="ruleSummary(selectedRule.id, selectedRule)" class="space-y-2">
          <h3 class="text-z-sm font-emphasis text-z-text-secondary">
            {{ t('guard.rules.summary') }}
          </h3>
          <p class="text-z-sm">
            {{ ruleSummary(selectedRule.id, selectedRule) }}
          </p>
          <div v-if="examples[selectedRule.id]?.length" class="flex flex-wrap items-center gap-2 text-z-xs">
            <span class="text-z-text-secondary">{{ t('guard.rules.examples') }}</span>
            <ZTag v-for="example in examples[selectedRule.id]" :key="example" size="small" class="font-mono">
              {{ example }}
            </ZTag>
          </div>
          <p v-if="examples[selectedRule.id]?.length" class="text-z-xs text-z-text-tertiary">
            {{ t('guard.rules.examplesHelp') }}
          </p>
        </section>
        <section v-if="config" class="space-y-2">
          <h3 class="text-z-sm font-emphasis text-z-text-secondary">
            {{ t('guard.rules.consequence') }}
          </h3>
          <p v-for="line in consequences" :key="line" class="rounded-z-lg bg-z-fill-quaternary px-3 py-2.5 text-z-sm">
            {{ line }}
          </p>
          <p class="rounded-z-lg bg-z-fill-quaternary px-3 py-2.5 text-z-sm">
            <b class="mr-2 font-emphasis">{{ t('guard.rules.currentAction') }}</b>{{ t(`guard.mode.${config.mode}`) }} · {{ t(`guard.flow.local.${config.localAction}`) }}
          </p>
          <p class="text-z-xs text-z-text-tertiary">
            {{ t('guard.rules.sharedNote') }}
          </p>
        </section>
        <details>
          <summary class="cursor-pointer text-z-sm font-emphasis text-z-text-secondary">
            {{ t('guard.rules.advanced') }}
          </summary>
          <div class="mt-3 space-y-3">
            <div v-for="field in ['pattern', 'allPatterns', 'anyPatterns', 'excludePatterns', 'authorizationExcludePatterns'] as const" :key="field">
              <p class="mb-2 text-z-sm font-medium">
                {{ field === 'authorizationExcludePatterns' ? t('guard.layout.authorizationExclusions') : t(`guard.flow.${field}`) }}
              </p>
              <pre class="max-h-52 overflow-auto whitespace-pre-wrap break-all rounded-z bg-z-fill-quaternary p-3 text-z-xs">{{ typeof selectedRule[field] === 'string' ? selectedRule[field] : selectedRule[field].join('\n') || '—' }}</pre>
            </div>
          </div>
        </details>
      </div>
    </ZDialog>
    <ZConfirmDialog v-model="confirmOpen" :title="t('common.actions.confirm')" :description="confirmDescription" @confirm="finishConfirm(true)" />
  </div>
</template>

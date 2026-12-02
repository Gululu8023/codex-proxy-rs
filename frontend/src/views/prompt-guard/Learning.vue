<script setup lang="ts">
import type { GuardCandidate, GuardCandidatePage, GuardRule } from '@/api/modules/claude'
import { defineTableColumns, ZButton, ZCard, ZConfirmDialog, ZDialog, ZForm, ZFormItem, ZIconButton, ZInput, ZPagination, ZSelect, ZSwitch, ZTable, ZTag, ZTextarea } from '@codex-proxy/ui'
import { ChevronRight, Plus, RefreshCw } from '@lucide/vue'
import { computed, ref, shallowRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { onBeforeRouteLeave } from 'vue-router'
import { actOnGuardCandidate, getGuardCandidates, saveGuardCandidate, updateGuardRuleMetadata } from '@/api/modules/claude'
import ProviderFilter from '@/components/ProviderFilter.vue'
import { useRequestState } from '@/composables/useRequestState'
import { GUARD_ACTIONS_TARGET } from './actions'
import { useGuardCategoryCatalog } from './category'
import GuardHelp from './components/GuardHelp.vue'
import { useGuardDisplay } from './display'
import { useGuardConfirm } from './useGuardConfirm'

const { t } = useI18n({ useScope: 'global' })
const { confirmOpen, confirmDescription, askConfirm, finishConfirm } = useGuardConfirm()
const request = useRequestState()
const mutation = useRequestState()
const { loading, error } = request
const { loading: saving, error: mutationError } = mutation
const { error: catalogError, customRuleOptions: categoryOptions } = useGuardCategoryCatalog()
const { protocolLabel } = useGuardDisplay()
const data = shallowRef<GuardCandidatePage | null>(null)
const provider = ref('')
const status = ref('pending')
const page = ref(1)
const pageSize = ref(25)
const open = ref(false)
const selected = shallowRef<GuardCandidate | null>(null)
const draft = ref<GuardRule | null>(null)
const rationale = ref('')
const baseline = ref('')
const dirty = computed(() => open.value && JSON.stringify({ rule: draft.value, rationale: rationale.value }) !== baseline.value)
const readonly = computed(() => selected.value?.status === 'published' || selected.value?.status === 'dismissed')
// 已发布规则只允许单独改名称和说明，后端在同一事务内停用、更新并重新发布，匹配内容不变。
const metadataEditable = computed(() => selected.value?.status === 'published' && !!selected.value.rule)
const metadataDirty = computed(() => metadataEditable.value && !!draft.value && (draft.value.name !== selected.value?.rule?.name || draft.value.summary !== selected.value?.rule?.summary))
// eslint-disable-next-line no-control-regex
const INVALID_METADATA = /[\u0000-\u001F\u007F-\u009F\u2028\u2029]/
/** 与后端一致：按 Unicode 字符计数，名称最多 40、说明最多 200；不允许换行和控制字符。 */
const metadataError = computed(() => {
  const value = draft.value
  if (!value)
    return ''
  if (INVALID_METADATA.test(value.name) || INVALID_METADATA.test(value.summary))
    return t('guard.learning.metadataInvalid')
  if (Array.from(value.name.trim()).length > 40)
    return t('guard.learning.nameTooLong')
  if (Array.from(value.summary.trim()).length > 200)
    return t('guard.learning.summaryTooLong')
  return ''
})
const statuses = computed(() => [
  '',
  'pending',
  'published',
  'dismissed',
  'disabled',
].map(value => ({
  value,
  label: value
    ? t(`guard.flow.status.${value}`)
    : t('common.status.all'),
})))
const columns = computed(() => defineTableColumns<GuardCandidate>([
  {
    key: 'id',
    label: 'ID',
    kind: 'numeric',
    size: 'xs',
    fixedWidth: true,
  },
  {
    key: 'rule',
    label: t('guard.ruleName'),
    kind: 'custom',
    size: '3xl',
  },
  {
    key: 'protocol',
    label: t('guard.layout.evidenceProvider'),
    kind: 'custom',
    size: 'md',
    fixedWidth: true,
  },
  {
    key: 'status',
    label: t('guard.flow.candidateStatus'),
    kind: 'custom',
    size: 'md',
    fixedWidth: true,
  },
  {
    key: 'evidenceCount',
    label: t('guard.flow.evidenceCount'),
    kind: 'numeric',
    size: 'md',
    fixedWidth: true,
  },
  {
    key: 'details',
    label: '',
    kind: 'actions',
    size: 'xs',
    fixedWidth: true,
  },
]))
// 待审核需要管理员处理，用警告色；其余为终态。
const statusTag: Record<GuardCandidate['status'], 'warning' | 'success' | 'default'> = {
  pending: 'warning',
  published: 'success',
  dismissed: 'default',
  disabled: 'default',
}
const patternFields = ['allPatterns', 'anyPatterns', 'excludePatterns'] as const
async function load() {
  const id = request.start()
  data.value = null
  try {
    const value = await getGuardCandidates({
      page: page.value,
      pageSize: pageSize.value,
      protocol: provider.value || undefined,
      status: status.value || undefined,
    }, { signal: request.signal })
    if (!request.isCurrent(id))
      return
    const last = Math.max(1, Math.ceil(value.total / pageSize.value))
    if (page.value > last) {
      page.value = last
      return
    }
    data.value = value
  }
  catch (cause) { request.fail(id, cause) }
  finally { request.finish(id) }
}
function edit(candidate: GuardCandidate | null) {
  selected.value = candidate
  draft.value = candidate?.rule
    ? JSON.parse(JSON.stringify(candidate.rule)) as GuardRule
    : {
        id: '',
        name: '',
        summary: '',
        category: 'malicious',
        pattern: '',
        weight: 50,
        strict: false,
        signalOnly: false,
        allPatterns: [],
        anyPatterns: [],
        excludePatterns: [],
      }
  rationale.value = candidate?.rationale ?? ''
  baseline.value = JSON.stringify({ rule: draft.value, rationale: rationale.value })
  open.value = true
}
async function save() {
  if (!draft.value || saving.value)
    return
  const id = mutation.start()
  try {
    const result = await saveGuardCandidate({
      id: selected.value?.id ?? 0,
      revision: selected.value?.revision ?? 0,
      rule: draft.value,
      rationale: rationale.value,
    })
    edit(result)
    await load()
  }
  catch (cause) { mutation.fail(id, cause) }
  finally { mutation.finish(id) }
}
async function saveMetadata() {
  if (!selected.value || !draft.value || saving.value || metadataError.value)
    return
  const id = mutation.start()
  try {
    const result = await updateGuardRuleMetadata({
      id: selected.value.id,
      revision: selected.value.revision,
      name: draft.value.name.trim(),
      summary: draft.value.summary.trim(),
    })
    edit(result)
    await load()
  }
  catch (cause) { mutation.fail(id, cause) }
  finally { mutation.finish(id) }
}
async function act(action: string) {
  if (!selected.value || saving.value || dirty.value)
    return
  if (action === 'publish' && !await askConfirm(t('guard.flow.publishConfirm')))
    return
  if (!selected.value || saving.value || dirty.value)
    return
  const id = mutation.start()
  try {
    const result = await actOnGuardCandidate({ id: selected.value.id, revision: selected.value.revision, action })
    edit(result)
    await load()
  }
  catch (cause) { mutation.fail(id, cause) }
  finally { mutation.finish(id) }
}
async function setOpen(value: boolean) {
  if (saving.value || (!value && dirty.value && !await askConfirm(t('integration.leaveDraft'))))
    return
  open.value = value
  if (!value) {
    draft.value = null
    selected.value = null
  }
}
onBeforeRouteLeave(async () => !saving.value && (!dirty.value || await askConfirm(t('integration.leaveDraft'))))
watch([provider, status, pageSize], () => {
  if (page.value === 1)
    void load()
  else page.value = 1
})
watch(page, load, { immediate: true })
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
      <ZButton type="primary" :disabled="saving || open" @click="edit(null)">
        <template #icon>
          <Plus class="size-4" />
        </template>
        {{ t('guard.flow.newRule') }}
      </ZButton>
    </Teleport>
    <div class="flex min-w-0 flex-wrap items-center gap-3">
      <ProviderFilter v-model="provider" :disabled="saving" />
      <ZSelect v-model="status" :options="statuses" class="w-40" :aria-label="t('guard.flow.candidateStatus')" />
    </div>
    <p v-if="error || catalogError || (!open && mutationError)" role="alert" class="text-z-error-text">
      {{ error || catalogError || mutationError }}
    </p>
    <ZCard>
      <template #title>
        <span class="flex items-center gap-1">{{ t('guard.lists.candidates') }}<GuardHelp :label="t('guard.lists.candidates')" :text="t('guard.flow.learningQueueHelp')" /></span>
      </template>
      <ZTable :key="provider" :columns="columns" :data="data?.items ?? []" :loading="loading" :empty-text="error || t('integration.empty')">
        <template #rule="{ row }">
          <span v-if="row.rule" class="block min-w-0">
            <span v-if="row.rule.name" class="block truncate">{{ row.rule.name }}</span>
            <span class="block truncate font-mono" :class="row.rule.name ? 'text-z-xs text-z-text-tertiary' : ''">{{ row.rule.id }}</span>
          </span>
          <span v-else class="text-z-text-tertiary">{{ t('guard.flow.evidenceOnly') }}</span>
        </template>
        <template #protocol="{ row }">
          {{ row.protocol === 'anthropic' || row.protocol === 'openai' ? protocolLabel(row.protocol) : t('common.providers.all') }}
        </template>
        <template #status="{ row }">
          <ZTag size="small" :type="statusTag[row.status]">
            {{ t(`guard.flow.status.${row.status}`) }}
          </ZTag>
        </template>
        <template #details="{ row }">
          <ZIconButton :aria-label="t('guard.details')" variant="link" @click="edit(row)">
            <ChevronRight class="size-4" />
          </ZIconButton>
        </template>
      </ZTable>
      <ZPagination v-if="data" :current-page="page" :page-size="pageSize" :total="data.total" :page-sizes="[25, 50, 100]" :disabled="loading" @current-change="page = $event" @size-change="pageSize = $event" />
    </ZCard>
    <ZDialog :model-value="open" :title="t('guard.flow.reviewCandidate')" width="64rem" @update:model-value="setOpen">
      <div v-if="draft" class="space-y-4">
        <p v-if="mutationError" role="alert" class="text-z-error-text">
          {{ mutationError }}
        </p>
        <p v-if="selected" class="text-z-sm">
          {{ t(`guard.flow.status.${selected.status}`) }} · {{ t('guard.flow.evidenceQuality') }}: {{ selected.evidenceQuality }}
        </p>
        <p v-if="selected?.evidenceQuality === 'legacy'" class="text-z-sm text-z-text-secondary">
          {{ t('guard.flow.legacyEvidence') }}
        </p>
        <details v-if="selected?.evidence">
          <summary class="cursor-pointer text-z-sm">
            {{ t('guard.flow.redactedEvidence') }}
          </summary><pre class="mt-2 max-h-60 overflow-auto whitespace-pre-wrap break-all rounded-z bg-z-fill-quaternary p-3 text-z-xs">{{ selected.evidence }}</pre>
        </details>
        <!-- 名称和说明是展示元数据，不进入匹配：草稿随规则一起保存，已发布规则可单独修改。 -->
        <fieldset :disabled="saving || (readonly && !metadataEditable)" class="m-0 min-w-0 border-0 p-0">
          <ZForm class="sm:grid-cols-2">
            <ZFormItem :label="t('guard.learning.name')" :description="t('guard.learning.nameHelp')">
              <ZInput v-model="draft.name" :placeholder="draft.id || 'custom_rule_name'" />
            </ZFormItem>
            <ZFormItem :label="t('guard.learning.summary')">
              <ZInput v-model="draft.summary" />
            </ZFormItem>
          </ZForm>
          <p v-if="metadataError" role="alert" class="mt-1 text-z-xs text-z-error-text">
            {{ metadataError }}
          </p>
        </fieldset>
        <fieldset :disabled="saving || readonly" class="m-0 min-w-0 border-0 p-0">
          <ZForm class="sm:grid-cols-2">
            <ZFormItem :label="t('guard.rule')">
              <ZInput v-model="draft.id" placeholder="custom_rule_name" />
            </ZFormItem>
            <!-- 类别目录加载失败时退回手工输入，服务端仍会校验类别。 -->
            <ZFormItem :label="t('guard.category')">
              <ZSelect v-if="categoryOptions.length" v-model="draft.category" filterable :options="categoryOptions" :aria-label="t('guard.category')" /><ZInput v-else v-model="draft.category" />
            </ZFormItem>
            <!-- 权重与两个开关同排、三类条件同排，两列网格中不留下孤立的单项。 -->
            <div class="grid min-w-0 gap-4 sm:col-span-2 sm:grid-cols-3">
              <ZFormItem :label="t('guard.weight')">
                <ZInput :model-value="String(draft.weight)" type="number" min="1" max="1000" @update:model-value="draft.weight = Number($event)" />
              </ZFormItem>
              <ZFormItem :label="t('guard.flow.strictRule')">
                <ZSwitch v-model="draft.strict" :disabled="saving || readonly" />
              </ZFormItem>
              <ZFormItem :label="t('guard.signalOnly')">
                <ZSwitch v-model="draft.signalOnly" :disabled="saving || readonly" />
              </ZFormItem>
            </div>
            <ZFormItem :label="t('guard.flow.pattern')" class="sm:col-span-2">
              <ZTextarea v-model="draft.pattern" :rows="3" maxlength="4096" :spellcheck="false" class="font-mono" />
            </ZFormItem>
            <div class="grid min-w-0 gap-4 sm:col-span-2 sm:grid-cols-3">
              <ZFormItem v-for="field in patternFields" :key="field" :label="t(`guard.flow.${field}`)" :description="t('guard.flow.onePatternPerLine')">
                <ZTextarea :model-value="draft[field].join('\n')" :rows="3" :spellcheck="false" class="font-mono" @update:model-value="draft[field] = $event.split('\n').filter(value => value.trim())" />
              </ZFormItem>
            </div>
            <ZFormItem :label="t('guard.flow.rationale')" class="sm:col-span-2">
              <ZTextarea v-model="rationale" :rows="3" maxlength="2048" />
            </ZFormItem>
          </ZForm>
        </fieldset>
      </div>
      <!-- 按对话框惯例放在 footer：次要与状态操作在左，保存草稿作为主操作在最右。 -->
      <template v-if="draft" #footer>
        <ZButton :disabled="saving" @click="setOpen(false)">
          {{ t('common.actions.close') }}
        </ZButton>
        <template v-if="selected">
          <ZButton v-if="selected.status === 'pending'" :disabled="saving || dirty" @click="act('dismiss')">
            {{ t('guard.flow.dismiss') }}
          </ZButton>
          <ZButton v-if="selected.status === 'published'" :disabled="saving || dirty" @click="act('disable')">
            {{ t('guard.flow.disable') }}
          </ZButton>
          <ZButton v-if="selected.status === 'dismissed'" :disabled="saving" @click="act('reopen')">
            {{ t('guard.flow.reopen') }}
          </ZButton>
          <ZButton v-if="!readonly && selected.evidenceQuality === 'complete'" :disabled="saving || dirty" @click="act('generate')">
            {{ t('guard.flow.generate') }}
          </ZButton>
          <ZButton v-if="!readonly && selected.rule" type="success" :disabled="saving || dirty" @click="act('publish')">
            {{ t('guard.flow.publish') }}
          </ZButton>
          <ZButton v-if="metadataEditable" type="primary" :loading="saving" :disabled="!metadataDirty || !!metadataError" @click="saveMetadata">
            {{ t('guard.learning.saveMetadata') }}
          </ZButton>
        </template>
        <ZButton v-if="!readonly" type="primary" :loading="saving" :disabled="!dirty || !draft.id || !draft.pattern || !!metadataError" @click="save">
          {{ t('guard.flow.saveDraft') }}
        </ZButton>
      </template>
    </ZDialog>
    <ZConfirmDialog v-model="confirmOpen" :title="t('common.actions.confirm')" :description="confirmDescription" @confirm="finishConfirm(true)" />
  </div>
</template>

<script setup lang="ts">
import type { GuardSettings } from '@/api/modules/claude'
import { ZButton, ZCard, ZConfirmDialog, ZDialog, ZForm, ZFormItem, ZInput, ZSegmented, ZSwitch } from '@codex-proxy/ui'
import { computed, nextTick, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { onBeforeRouteLeave } from 'vue-router'
import { useGuardConfirm } from '../useGuardConfirm'
import { useGuardSettingsDraft } from '../useGuardSettingsDraft'
import GuardHelp from './GuardHelp.vue'

export type GuardSettingsSection = 'local' | 'review' | 'lock' | 'learning'

const props = defineProps<{ section?: GuardSettingsSection }>()
const emit = defineEmits<{ saved: [settings: GuardSettings] }>()
const open = defineModel<boolean>({ required: true })

/**
 * Moderations 分类阈值的出厂值（bps），与后端 `default_moderation_thresholds` 一致，只用于「恢复默认」。
 * 类别集合由服务端固定，表单只编辑草稿里已有的类别，不增删键。
 */
const MODERATION_DEFAULTS: Record<string, number> = {
  'harassment': 9800,
  'harassment/threatening': 9000,
  'hate': 6500,
  'hate/threatening': 6500,
  'illicit': 9500,
  'illicit/violent': 9500,
  'self-harm': 6500,
  'self-harm/intent': 8500,
  'self-harm/instructions': 6500,
  'sexual': 6500,
  'sexual/minors': 6500,
  'violence': 9500,
  'violence/graphic': 9500,
}

const { t, te } = useI18n({ useScope: 'global' })
const { confirmOpen, confirmDescription, askConfirm, finishConfirm } = useGuardConfirm()
const { draft, dirty, conflict, serverSettings, loading, error, saving, saveError, load, save, compare, comparison, clearSecret } = useGuardSettingsDraft()
const body = ref<HTMLElement | null>(null)
const config = computed(() => draft.value?.config)
const busy = computed(() => loading.value || saving.value)
const key = computed({
  get: () => config.value?.reviewApiKey ?? '',
  set: (value: string) => {
    if (config.value)
      config.value.reviewApiKey = value || undefined
  },
})
const modes = computed(() => ['enforce', 'observe'].map(value => ({
  value,
  label: t(`guard.mode.${value}`),
})))
const localActions = computed(() => ['block', 'warn'].map(value => ({
  value,
  label: t(`guard.flow.local.${value}`),
})))
const scopes = computed(() => ['local_candidates', 'all'].map(value => ({
  value,
  label: t(`guard.flow.scope.${value}`),
})))
const requestModes = [
  { value: 'chat_completions', label: 'Chat Completions' },
  { value: 'moderations', label: 'Moderations' },
]
function moderationLabel(category: string) {
  const name = `guard.flow.moderationCategory.${category}`
  return te(name)
    ? t(name)
    : category
}

const inRange = (value: number, min: number, max: number) => Number.isFinite(value) && value >= min && value <= max
/** 前端只做即时提示，范围与后端 `PromptGuardConfig::validate` 一致；保存结果仍以服务端校验为准。 */
const errors = computed(() => {
  const result = { local: [] as string[], review: [] as string[], lock: [] as string[] }
  const value = config.value
  if (!value)
    return result
  if (!inRange(value.threshold, 1, 1000))
    result.local.push(t('guard.settings.errors.threshold'))
  if (!inRange(value.strictThreshold, 1, 1000) || value.strictThreshold < value.threshold)
    result.local.push(t('guard.settings.errors.strictThreshold'))
  if (!inRange(value.reviewMaxConcurrent, 1, 64))
    result.review.push(t('guard.settings.errors.maxConcurrent'))
  if (!inRange(value.timeoutSeconds, 1, 60))
    result.review.push(t('guard.settings.errors.timeout'))
  if (!inRange(value.maxTextChars, 1, 262144))
    result.review.push(t('guard.settings.errors.maxChars'))
  if (value.reviewRequestMode === 'chat_completions' && !inRange(value.confidenceThresholdBps, 1, 10000))
    result.review.push(t('guard.settings.errors.confidence'))
  if (value.reviewRequestMode === 'moderations' && Object.values(value.moderationThresholds).some(bps => !inRange(bps, 1, 10000)))
    result.review.push(t('guard.settings.errors.moderation'))
  if (value.reviewEnabled) {
    if (!value.reviewUrl.trim())
      result.review.push(t('guard.settings.errors.reviewUrl'))
    if (!value.reviewModel.trim())
      result.review.push(t('guard.settings.errors.reviewModel'))
    // 省略 Key 表示保留已保存的 Key 池；空字符串表示清除。
    if (!value.reviewApiKey?.trim() && (!value.hasApiKey || value.reviewApiKey === ''))
      result.review.push(t('guard.settings.errors.reviewKey'))
  }
  if (!inRange(value.conversationLockTtlHours, 1, 720))
    result.lock.push(t('guard.settings.errors.lockHours'))
  return result
})
const invalid = computed(() => Object.values(errors.value).some(list => list.length > 0))

function resetModeration() {
  if (config.value)
    config.value.moderationThresholds = { ...MODERATION_DEFAULTS }
}
function clearKey() {
  if (!config.value)
    return
  config.value.reviewApiKey = ''
  config.value.hasApiKey = false
}
async function submit() {
  if (invalid.value || !dirty.value)
    return
  const result = await save()
  if (!result)
    return
  emit('saved', result)
  open.value = false
}
async function close() {
  if (busy.value || (dirty.value && !await askConfirm(t('integration.discardDraft'))))
    return
  open.value = false
}
watch(open, async (value) => {
  if (!value) {
    clearSecret()
    draft.value = null
    return
  }
  await load()
  await nextTick()
  // 从概览配置栏进入时直接定位到对应分组。
  if (props.section)
    body.value?.querySelector(`[data-section="${props.section}"]`)?.scrollIntoView({ block: 'start' })
})
// 弹窗挂在页面里，离开页面也要拦截未保存草稿。
onBeforeRouteLeave(async () => !open.value || !dirty.value || await askConfirm(t('integration.leaveDraft')))
</script>

<template>
  <ZDialog :model-value="open" :title="t('guard.settings.title')" width="45rem" @update:model-value="value => value ? open = true : close()">
    <div ref="body" class="max-h-[65vh] min-w-0 overflow-y-auto pr-1">
      <p v-if="error || saveError" role="alert" class="mb-3 text-z-error-text">
        {{ error || saveError }}
      </p>
      <ZCard v-if="conflict" :title="t('integration.compare')" class="mb-4">
        <p role="alert" class="mb-3 text-z-warning-text">
          {{ t('integration.conflict') }}
        </p>
        <div class="flex gap-2">
          <ZButton :loading="loading" @click="compare">
            {{ t('integration.compare') }}
          </ZButton>
          <ZButton :disabled="busy" @click="load">
            {{ t('common.actions.refresh') }}
          </ZButton>
        </div>
        <div v-if="serverSettings && draft" class="mt-3 grid gap-3 sm:grid-cols-2">
          <div><p>{{ t('integration.localDraft') }}</p><pre class="whitespace-pre-wrap break-all text-z-xs">{{ comparison(draft) }}</pre></div>
          <div><p>{{ t('integration.serverVersion', { revision: serverSettings.configRevision }) }}</p><pre class="whitespace-pre-wrap break-all text-z-xs">{{ comparison(serverSettings) }}</pre></div>
        </div>
      </ZCard>
      <ZForm v-if="config" class="min-w-0">
        <fieldset :disabled="busy" class="m-0 grid min-w-0 gap-0 border-0 p-0">
          <section data-section="local" class="grid gap-4 border-b border-z-border pb-6">
            <h3 class="text-z font-emphasis text-z-text">
              {{ t('guard.layout.local') }}
            </h3>
            <div>
              <ZSwitch v-model="config.enabled" :label="t('settings.promptGuard.enabled')" />
              <p v-if="!config.enabled" class="mt-1.5 text-z-xs text-z-text-tertiary">
                {{ t('guard.settings.offHint') }}
              </p>
            </div>
            <div class="grid gap-4 sm:grid-cols-2">
              <ZFormItem :label="t('guard.modeLabel')">
                <ZSegmented v-model="config.mode" class="w-full" :options="modes" :aria-label="t('guard.modeLabel')" />
              </ZFormItem>
              <ZFormItem :label="t('guard.flow.localAction')">
                <ZSegmented v-model="config.localAction" class="w-full" :options="localActions" :aria-label="t('guard.flow.localAction')" />
              </ZFormItem>
            </div>
            <p v-if="config.mode === 'observe'" class="-mt-2 text-z-xs text-z-text-tertiary">
              {{ t('guard.settings.observeHint') }}
            </p>
            <div class="grid gap-4 sm:grid-cols-2">
              <ZFormItem :label="t('guard.flow.threshold')">
                <ZInput :model-value="String(config.threshold)" type="number" min="1" max="1000" @update:model-value="config.threshold = Number($event)">
                  <template #suffix>
                    {{ t('guard.settings.points') }}
                  </template>
                </ZInput>
              </ZFormItem>
              <ZFormItem :label="t('guard.flow.strictThreshold')">
                <ZInput :model-value="String(config.strictThreshold)" type="number" :min="config.threshold" max="1000" @update:model-value="config.strictThreshold = Number($event)">
                  <template #suffix>
                    {{ t('guard.settings.points') }}
                  </template>
                </ZInput>
              </ZFormItem>
            </div>
            <div class="flex items-center gap-1">
              <ZSwitch v-model="config.strictTerminalEnabled" :label="t('guard.flow.strictTerminal')" />
              <GuardHelp :label="t('guard.flow.strictTerminal')" :text="t('guard.flow.strictHelp')" />
            </div>
            <p v-if="errors.local.length" role="alert" class="text-z-xs text-z-error-text">
              {{ errors.local.join(' · ') }}
            </p>
          </section>

          <section data-section="review" class="grid gap-4 border-b border-z-border py-6">
            <div class="flex items-center justify-between gap-3">
              <h3 class="text-z font-emphasis text-z-text">
                {{ t('guard.layout.review') }}
              </h3>
              <ZSwitch v-model="config.reviewEnabled" :aria-label="t('guard.flow.reviewEnabled')" />
            </div>
            <p v-if="!config.reviewEnabled" class="-mt-2 text-z-xs text-z-text-tertiary">
              {{ t('guard.settings.reviewOff') }}
            </p>
            <template v-else>
              <div class="grid gap-4 sm:grid-cols-2">
                <ZFormItem :label="t('guard.flow.reviewScope')">
                  <ZSegmented v-model="config.scope" class="w-full" :options="scopes" :aria-label="t('guard.flow.reviewScope')" />
                </ZFormItem>
                <ZFormItem :label="t('guard.flow.requestMode')">
                  <ZSegmented v-model="config.reviewRequestMode" class="w-full" :options="requestModes" :aria-label="t('guard.flow.requestMode')" />
                </ZFormItem>
                <ZFormItem :label="t('settings.promptGuard.url')" :description="t('settings.promptGuard.egress')">
                  <ZInput v-model="config.reviewUrl" :placeholder="`https://review.example.com/v1/${config.reviewRequestMode === 'moderations' ? 'moderations' : 'chat/completions'}`" />
                </ZFormItem>
                <ZFormItem :label="t('settings.promptGuard.model')">
                  <ZInput v-model="config.reviewModel" />
                </ZFormItem>
              </div>
              <ZFormItem :label="t('guard.flow.keyPool')" :description="t('guard.flow.keyPoolHelp', { count: config.apiKeyCount })">
                <div class="flex flex-wrap gap-2">
                  <ZInput v-model="key" type="password" autocomplete="new-password" :aria-label="t('guard.flow.keyPool')" class="min-w-48 flex-1" />
                  <ZButton :disabled="!config.hasApiKey" @click="clearKey">
                    {{ t('settings.promptGuard.clearKey') }}
                  </ZButton>
                </div>
              </ZFormItem>
              <div class="flex items-center gap-1">
                <ZSwitch v-model="config.reviewFailClosed" :label="t('guard.flow.failClosed')" />
                <GuardHelp :label="t('guard.flow.failClosed')" :text="t('guard.flow.failHelp')" />
              </div>
              <details class="group">
                <summary class="cursor-pointer text-z-sm font-emphasis text-z-text-secondary">
                  {{ t('guard.settings.advanced') }}
                </summary>
                <div class="mt-3 grid gap-4 sm:grid-cols-4">
                  <ZFormItem :label="t('guard.flow.maxConcurrent')">
                    <ZInput :model-value="String(config.reviewMaxConcurrent)" type="number" min="1" max="64" @update:model-value="config.reviewMaxConcurrent = Number($event)" />
                  </ZFormItem>
                  <ZFormItem :label="t('settings.promptGuard.timeout')">
                    <ZInput :model-value="String(config.timeoutSeconds)" type="number" min="1" max="60" @update:model-value="config.timeoutSeconds = Number($event)">
                      <template #suffix>
                        {{ t('settings.units.seconds') }}
                      </template>
                    </ZInput>
                  </ZFormItem>
                  <ZFormItem :label="t('settings.promptGuard.budget')">
                    <ZInput :model-value="String(config.maxTextChars)" type="number" min="1" max="262144" @update:model-value="config.maxTextChars = Number($event)" />
                  </ZFormItem>
                  <ZFormItem v-if="config.reviewRequestMode === 'chat_completions'" :label="t('settings.promptGuard.threshold')">
                    <ZInput :model-value="String(config.confidenceThresholdBps / 100)" type="number" min="0.01" max="100" step="0.01" @update:model-value="config.confidenceThresholdBps = Math.round(Number($event) * 100)">
                      <template #suffix>
                        %
                      </template>
                    </ZInput>
                  </ZFormItem>
                </div>
                <div v-if="config.reviewRequestMode === 'moderations'" class="mt-4">
                  <div class="mb-2 flex items-center justify-between gap-3">
                    <span class="flex items-center gap-1 text-z-sm font-emphasis text-z-text">
                      {{ t('guard.flow.moderationThresholds') }}
                      <GuardHelp :label="t('guard.flow.moderationThresholds')" :text="t('guard.settings.moderationHelp')" />
                    </span>
                    <ZButton size="small" @click="resetModeration">
                      {{ t('guard.settings.resetDefaults') }}
                    </ZButton>
                  </div>
                  <div class="grid gap-x-6 gap-y-2 sm:grid-cols-2">
                    <div v-for="(_, category) in config.moderationThresholds" :key="category" class="flex min-w-0 items-center gap-2.5">
                      <span class="w-26 shrink-0 text-z-sm text-z-text">{{ moderationLabel(category) }}</span>
                      <span class="min-w-0 flex-1 truncate font-mono text-z-xs text-z-text-tertiary" :title="category">{{ category }}</span>
                      <ZInput class="w-24! shrink-0" :aria-label="moderationLabel(category)" :model-value="String((config.moderationThresholds[category] ?? 0) / 100)" type="number" min="0.01" max="100" step="0.01" @update:model-value="config.moderationThresholds[category] = Math.round(Number($event) * 100)">
                        <template #suffix>
                          %
                        </template>
                      </ZInput>
                    </div>
                  </div>
                </div>
              </details>
            </template>
            <p v-if="errors.review.length" role="alert" class="text-z-xs text-z-error-text">
              {{ errors.review.join(' · ') }}
            </p>
          </section>

          <section v-if="config" data-section="lock" class="grid gap-4 border-b border-z-border py-6">
            <div class="flex items-center justify-between gap-3">
              <h3 class="flex items-center gap-1 text-z font-emphasis text-z-text">
                {{ t('guard.layout.locks') }}
                <GuardHelp :label="t('guard.layout.locks')" :text="t('guard.flow.lockHelp')" />
              </h3>
              <ZSwitch v-model="config.conversationLockEnabled" :aria-label="t('guard.flow.lockEnabled')" />
            </div>
            <p v-if="!config.conversationLockEnabled" class="-mt-2 text-z-xs text-z-text-tertiary">
              {{ t('guard.settings.lockOff') }}
            </p>
            <ZFormItem v-else :label="t('guard.flow.lockHours')" class="max-w-64">
              <ZInput :model-value="String(config.conversationLockTtlHours)" type="number" min="1" max="720" @update:model-value="config.conversationLockTtlHours = Number($event)">
                <template #suffix>
                  {{ t('settings.affinity.hours') }}
                </template>
              </ZInput>
            </ZFormItem>
            <p v-if="errors.lock.length" role="alert" class="text-z-xs text-z-error-text">
              {{ errors.lock.join(' · ') }}
            </p>
          </section>

          <section v-if="config" data-section="learning" class="grid gap-4 pt-6">
            <div class="flex items-center justify-between gap-3">
              <h3 class="flex items-center gap-1 text-z font-emphasis text-z-text">
                {{ t('guard.settings.learning') }}
                <GuardHelp :label="t('guard.settings.learning')" :text="t('guard.flow.learningHelp')" />
              </h3>
              <ZSwitch v-model="config.learningEnabled" :aria-label="t('guard.flow.learningEnabled')" />
            </div>
            <p v-if="!config.learningEnabled" class="-mt-2 text-z-xs text-z-text-tertiary">
              {{ t('guard.settings.learningOff') }}
            </p>
            <ZFormItem v-else-if="config.reviewRequestMode === 'moderations'" :label="t('guard.flow.learningModel')" :description="t('guard.flow.learningModelHelp')" class="max-w-96">
              <ZInput v-model="config.learningModel" />
            </ZFormItem>
          </section>
        </fieldset>
      </ZForm>
    </div>
    <template #footer>
      <span class="mr-auto text-z-xs" :class="invalid ? 'text-z-error-text' : 'text-z-warning-text'">
        {{ invalid ? t('guard.settings.invalid') : dirty ? t('guard.settings.unsaved') : '' }}
      </span>
      <ZButton :disabled="saving" @click="close">
        {{ t('common.actions.cancel') }}
      </ZButton>
      <ZButton type="primary" :loading="saving" :disabled="!dirty || invalid || loading || conflict" @click="submit">
        {{ t('guard.save') }}
      </ZButton>
    </template>
    <ZConfirmDialog v-model="confirmOpen" :title="t('common.actions.confirm')" :description="confirmDescription" @confirm="finishConfirm(true)" />
  </ZDialog>
</template>

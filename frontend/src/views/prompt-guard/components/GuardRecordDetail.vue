<script setup lang="ts">
import type { GuardPolicy, GuardRecord } from '@/api/modules/claude'
import { defineTableColumns, ZDialog, ZTable, ZTag } from '@codex-proxy/ui'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { useGuardDisplay } from '../display'
import GuardActionCell from './GuardActionCell.vue'

const props = defineProps<{ record: GuardRecord | null, rules: Map<string, GuardPolicy['rules'][number]> }>()
const open = defineModel<boolean>({ required: true })
const { t } = useI18n({ useScope: 'global' })
const { ruleName, upstream } = useGuardDisplay()
const assessment = computed(() => props.record?.assessment)
const hitColumns = computed(() => defineTableColumns<NonNullable<GuardRecord['assessment']>['hits'][number]>([
  {
    key: 'ruleId',
    label: t('guard.ruleName'),
    kind: 'custom',
    size: '3xl',
  },
  {
    key: 'source',
    label: t('guard.source'),
    kind: 'mono',
    size: '2xl',
  },
  {
    key: 'origin',
    label: t('guard.origin'),
    kind: 'identity',
    size: 'lg',
  },
  {
    key: 'representation',
    label: t('guard.representation'),
    kind: 'identity',
    size: 'lg',
  },
  {
    key: 'weight',
    label: t('guard.weight'),
    kind: 'numeric',
    size: 'sm',
  },
  {
    key: 'effectiveWeight',
    label: t('guard.effectiveWeight'),
    kind: 'numeric',
    size: 'md',
  },
]))
function reviewScore() {
  const review = assessment.value?.review
  if (!review)
    return t('guard.notReviewed')
  return review.confidenceBps === null
    ? t('guard.inconclusive')
    : `${review.confidenceBps / 100}% / ${review.thresholdBps / 100}%`
}
function lockState(policy: NonNullable<NonNullable<GuardRecord['assessment']>['upstreamPolicy']>) {
  if (!policy.recorded)
    return t('guard.flow.lockUnknown')
  if (policy.code === 'refusal')
    return t('guard.records.refusalNoLock')
  return policy.lockApplied
    ? t('guard.flow.lockApplied')
    : t('guard.flow.noLock')
}
</script>

<template>
  <ZDialog v-model="open" :title="t('guard.details')" width="68rem">
    <div v-if="record" class="space-y-4">
      <p class="break-all font-mono text-z-sm">
        {{ record.requestId }}
      </p>
      <template v-if="assessment">
        <div class="flex flex-wrap items-center gap-2 text-z-sm">
          <GuardActionCell :assessment="assessment" />
          <ZTag size="small">
            {{ t(`guard.coverage.${assessment.coverage}`) }}
          </ZTag>
          <span class="font-mono text-z-xs text-z-text-secondary">{{ assessment.reasonCode ?? '—' }}</span>
        </div>
        <div v-if="assessment.upstreamPolicy" class="flex flex-wrap items-center gap-2 rounded-z-lg bg-z-error-container px-3 py-2.5 text-z-sm" role="status">
          <b class="font-emphasis">{{ t('guard.records.upstream') }}</b>
          <ZTag size="small" :type="upstream(assessment.upstreamPolicy.code).type">
            {{ upstream(assessment.upstreamPolicy.code).label }}
          </ZTag>
          <span class="font-mono text-z-xs text-z-text-secondary">{{ assessment.upstreamPolicy.code }}</span>
          <span class="text-z-text-secondary">· {{ assessment.upstreamPolicy.recorded ? t('guard.flow.feedbackRecorded') : t('guard.flow.feedbackFailed') }} · {{ lockState(assessment.upstreamPolicy) }}</span>
        </div>
        <dl class="grid grid-cols-2 gap-3 text-z-sm sm:grid-cols-4">
          <div v-for="key in ['rawScore', 'signalScore', 'auditScore', 'decisionScore', 'localMs', 'totalMs', 'evaluationCount', 'reuseCount'] as const" :key="key" class="rounded-z-lg bg-z-fill-quaternary px-3 py-2.5">
            <dt class="text-z-xs text-z-text-secondary">
              {{ t(`guard.${key}`) }}
            </dt>
            <dd class="mt-1 font-mono font-emphasis">
              {{ assessment[key] }}
            </dd>
          </div>
        </dl>
        <p class="text-z-sm">
          {{ t('guard.reviewScore') }}: {{ reviewScore() }}
        </p>
        <p v-if="assessment.review" class="text-z-sm">
          {{ t('guard.projection', { selected: assessment.review.selectedBlocks, blocks: assessment.review.omittedBlocks, chars: assessment.review.omittedChars }) }} · {{ assessment.review.projection }} · {{ assessment.review.redacted ? t('guard.redacted') : t('guard.originalPolicy') }}
        </p>
        <p class="break-all font-mono text-z-xs text-z-text-tertiary">
          {{ assessment.policyVersion }} / {{ assessment.rulesVersion }} / {{ assessment.normalizationVersion }}
        </p>
        <ZTable :columns="hitColumns" :data="assessment.hits" :empty-text="t('integration.empty')">
          <template #ruleId="{ row }">
            <span class="block min-w-0">
              <span class="block truncate font-emphasis">{{ ruleName(row.ruleId, rules.get(row.ruleId)) }}</span>
              <span class="block truncate font-mono text-z-xs text-z-text-tertiary">{{ row.ruleId }}</span>
            </span>
          </template>
        </ZTable>
        <p v-if="assessment.omittedHits" class="text-z-sm">
          {{ t('guard.omittedHits', { count: assessment.omittedHits }) }}
        </p>
      </template>
      <p v-else>
        {{ t('guard.missingHelp') }}
      </p>
      <RouterLink class="text-z-primary" :to="{ path: '/usage', query: { requestId: record.requestId } }">
        {{ t('guard.usageLink') }}
      </RouterLink>
    </div>
  </ZDialog>
</template>

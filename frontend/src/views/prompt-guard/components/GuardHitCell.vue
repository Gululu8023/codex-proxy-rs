<script setup lang="ts">
import type { GuardAssessment, GuardPolicy } from '@/api/modules/claude'
import { ZTag } from '@codex-proxy/ui'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { hitTagType, isPolicyRejection, representativeHit, useGuardDisplay } from '../display'

const props = defineProps<{ assessment: GuardAssessment | null, rules: Map<string, GuardPolicy['rules'][number]> }>()
const { t } = useI18n({ useScope: 'global' })
const { ruleName } = useGuardDisplay()
const hit = computed(() => props.assessment
  ? representativeHit(props.assessment.hits)
  : null)
const rule = computed(() => hit.value
  ? props.rules.get(hit.value.first.ruleId)
  : undefined)
</script>

<template>
  <span v-if="!assessment" class="text-z-text-tertiary">—</span>
  <span v-else-if="hit" class="inline-flex min-w-0 items-center gap-1.5">
    <ZTag size="small" :type="hitTagType(hit.first, rule)" :title="hit.first.ruleId" class="min-w-0 truncate">{{ ruleName(hit.first.ruleId, rule) }}</ZTag>
    <ZTag v-if="hit.rest" size="small">+{{ hit.rest }}</ZTag>
  </span>
  <!-- 上游策略拒绝而本地没有记录命中，只说明本地未拦下，不等于规则漏检；模型拒答不属于策略拒绝。 -->
  <ZTag v-else-if="isPolicyRejection(assessment.upstreamPolicy?.code)" size="small" type="warning" :title="t('guard.records.localMissHelp')">
    {{ t('guard.records.localMiss') }}
  </ZTag>
  <span v-else class="text-z-text-tertiary">{{ t('guard.records.noHit') }}</span>
</template>

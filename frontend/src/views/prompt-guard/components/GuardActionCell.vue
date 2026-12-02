<script setup lang="ts">
import type { GuardAction, GuardAssessment } from '@/api/modules/claude'
import { ZTag } from '@codex-proxy/ui'
import { useI18n } from 'vue-i18n'
import { useGuardDisplay } from '../display'

defineProps<{ assessment: GuardAssessment | null }>()
const { t } = useI18n({ useScope: 'global' })
const { upstream } = useGuardDisplay()
const ACTION_TAGS: Partial<Record<GuardAction, 'danger' | 'warning'>> = {
  block: 'danger',
  warn: 'warning',
  coverage_error: 'warning',
}
</script>

<template>
  <span class="block min-w-0">
    <span class="inline-flex flex-wrap items-center gap-1.5">
      <ZTag size="small" :type="assessment ? ACTION_TAGS[assessment.action] ?? 'default' : 'default'">{{ t(`guard.action.${assessment?.action ?? 'missing'}`) }}</ZTag>
      <ZTag v-if="assessment?.upstreamPolicy" size="small" :type="upstream(assessment.upstreamPolicy.code).type" :title="assessment.upstreamPolicy.code">{{ upstream(assessment.upstreamPolicy.code).label }}</ZTag>
    </span>
    <span v-if="assessment?.mode === 'observe'" class="block text-z-xs text-z-text-tertiary">{{ t('guard.would', { action: t(`guard.action.${assessment.wouldAction}`) }) }}</span>
  </span>
</template>

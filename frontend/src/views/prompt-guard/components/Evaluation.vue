<script setup lang="ts">
import type { GuardAssessment, GuardPolicy } from '@/api/modules/claude'
import { ZButton, ZCard, ZSelect, ZTextarea } from '@codex-proxy/ui'
import { computed, ref, shallowRef } from 'vue'
import { useI18n } from 'vue-i18n'
import { evaluateGuard } from '@/api/modules/claude'
import { useRequestState } from '@/composables/useRequestState'
import GuardActionCell from './GuardActionCell.vue'
import GuardHelp from './GuardHelp.vue'
import GuardHitCell from './GuardHitCell.vue'

defineProps<{ rules: Map<string, GuardPolicy['rules'][number]> }>()
const { t } = useI18n({ useScope: 'global' })
const text = ref('')
const origin = ref('current_user')
const result = shallowRef<GuardAssessment | null>(null)
const request = useRequestState()
const { loading, error } = request
const origins = computed(() => [
  'current_user',
  'system',
  'history',
  'tool_output',
].map(value => ({
  value,
  label: t(`guard.flow.origin.${value}`),
})))
async function evaluate() {
  const id = request.start()
  result.value = null
  try {
    const value = await evaluateGuard({ text: text.value, origin: origin.value }, { signal: request.signal })
    if (request.isCurrent(id))
      result.value = value
  }
  catch (cause) { request.fail(id, cause) }
  finally { request.finish(id) }
}
</script>

<template>
  <ZCard>
    <template #title>
      <span class="flex items-center gap-1">{{ t('guard.flow.evaluate') }}<GuardHelp :label="t('guard.flow.evaluate')" :text="t('guard.flow.evaluateHelp')" /></span>
    </template>
    <div class="space-y-3">
      <div class="flex min-w-0 flex-wrap items-start gap-2.5">
        <ZSelect v-model="origin" :options="origins" :aria-label="t('guard.origin')" class="w-36" />
        <ZTextarea v-model="text" :rows="1" :autosize="{ minRows: 1, maxRows: 8 }" maxlength="262144" :spellcheck="false" :placeholder="t('guard.flow.evaluationText')" :aria-label="t('guard.flow.evaluationText')" class="min-w-48 flex-1 font-mono" />
        <ZButton type="primary" :loading="loading" :disabled="!text.trim()" @click="evaluate">
          {{ t('guard.flow.evaluateAction') }}
        </ZButton>
      </div>
      <p v-if="error" role="alert" class="text-z-error-text">
        {{ error }}
      </p>
      <div v-if="result" class="flex flex-wrap items-center gap-3 border-t border-z-border pt-3 text-z-sm">
        <GuardActionCell :assessment="result" />
        <span class="text-z-text-secondary">{{ t('guard.decisionScore') }} <b class="font-mono text-z-text">{{ result.decisionScore }}</b> · {{ t('guard.auditScore') }} <b class="font-mono text-z-text">{{ result.auditScore }}</b></span>
        <GuardHitCell :assessment="result" :rules="rules" />
      </div>
    </div>
  </ZCard>
</template>

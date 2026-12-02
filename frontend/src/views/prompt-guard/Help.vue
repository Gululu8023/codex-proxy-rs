<script setup lang="ts">
import { ZCard } from '@codex-proxy/ui'
import { ChevronRight } from '@lucide/vue'
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'

interface HelpSection {
  id: string
  /** steps 为带序号的流程，cards 为并列要点，text 为单段说明 */
  kind: 'steps' | 'cards' | 'text'
  items?: string[]
  intro?: boolean
  note?: boolean
  /** 步骤少且短时横排，用箭头连接 */
  row?: boolean
}

const { t } = useI18n({ useScope: 'global' })
// 文案只写能由 api.md 与 architecture.md 的 Prompt 审查章节推出的现状。
const groups: { id: string, sections: HelpSection[] }[] = [
  {
    id: 'start',
    sections: [
      {
        id: 'rollout',
        kind: 'steps',
        items: ['observe', 'review', 'tune', 'enforce'],
        intro: true,
        note: true,
        row: true,
      },
      {
        id: 'flow',
        kind: 'steps',
        items: [
          'body',
          'score',
          'action',
          'review',
          'finish',
        ],
        intro: true,
      },
    ],
  },
  {
    id: 'config',
    sections: [
      {
        id: 'local',
        kind: 'cards',
        items: ['mode', 'threshold', 'strict'],
      },
      {
        id: 'review',
        kind: 'cards',
        items: ['scope', 'format', 'fail', 'privacy'],
        intro: true,
      },
      {
        id: 'upstream',
        kind: 'cards',
        items: ['terminal', 'cyber', 'lock', 'refusal'],
      },
    ],
  },
  {
    id: 'ops',
    sections: [
      {
        id: 'learning',
        kind: 'steps',
        items: [
          'evidence',
          'draft',
          'audit',
          'publish',
        ],
        intro: true,
        note: true,
      },
      {
        id: 'reading',
        kind: 'cards',
        items: ['records', 'profiles'],
      },
    ],
  },
  {
    id: 'reference',
    sections: [
      { id: 'coverage', kind: 'text' },
      {
        id: 'faq',
        kind: 'cards',
        items: ['missing', 'queue', 'redaction'],
      },
    ],
  },
]
const active = ref('rollout')
const content = ref<HTMLElement | null>(null)
function jump(id: string) {
  active.value = id
  content.value?.querySelector(`[data-help="${id}"]`)?.scrollIntoView({ behavior: 'smooth', block: 'start' })
}
</script>

<template>
  <div class="grid min-w-0 items-start gap-5 lg:grid-cols-[13rem_minmax(0,1fr)]">
    <!-- 分组名是不可点的小标题；目录项缩进并挂在左侧竖线上，选中项竖线变主色。 -->
    <ZCard as="nav" padding="compact" class="top-4 grid gap-4 lg:sticky" :aria-label="t('guard.tabs.help')">
      <div v-for="group in groups" :key="group.id" class="grid gap-1.5">
        <span class="px-2 text-z-xs font-heavy tracking-wide text-z-text-tertiary">{{ t(`guard.help.groups.${group.id}`) }}</span>
        <div class="ml-2 grid gap-0.5 border-l border-z-border-secondary pl-2">
          <button
            v-for="section in group.sections"
            :key="section.id"
            type="button"
            class="relative cursor-pointer rounded-z-lg px-3 py-1.5 text-left text-z-sm before:absolute before:top-1.5 before:bottom-1.5 before:-left-2.25 before:w-0.5 before:rounded-full"
            :class="active === section.id ? 'bg-z-blue-container font-emphasis text-z-blue-on-container before:bg-z-primary' : 'text-z-text-secondary hover:bg-z-fill-quaternary hover:text-z-text'"
            @click="jump(section.id)"
          >
            {{ t(`guard.help.${section.id}.title`) }}
          </button>
        </div>
      </div>
    </ZCard>
    <div ref="content" class="grid min-w-0 gap-5">
      <template v-for="group in groups" :key="group.id">
        <ZCard v-for="section in group.sections" :key="section.id" :data-help="section.id" :title="t(`guard.help.${section.id}.title`)" :description="section.intro ? t(`guard.help.${section.id}.intro`) : undefined" class="scroll-mt-4">
          <p v-if="section.kind === 'text'" class="text-z-sm leading-6 text-z-text-secondary">
            {{ t(`guard.help.${section.id}.text`) }}
          </p>
          <ol v-else-if="section.kind === 'steps' && section.row" class="grid gap-2 sm:grid-cols-2 xl:flex xl:items-stretch">
            <template v-for="(item, index) in section.items" :key="item">
              <li v-if="index" class="hidden shrink-0 items-center text-z-text-quaternary xl:flex" aria-hidden="true">
                <ChevronRight class="size-4" />
              </li>
              <li class="min-w-0 flex-1 rounded-z-lg bg-z-fill-quaternary px-3.5 py-3">
                <b class="block text-z-sm font-emphasis">{{ index + 1 }} {{ t(`guard.help.${section.id}.${item}.title`) }}</b>
                <span class="mt-0.5 block text-z-xs leading-5 text-z-text-secondary">{{ t(`guard.help.${section.id}.${item}.body`) }}</span>
              </li>
            </template>
          </ol>
          <ol v-else-if="section.kind === 'steps'" class="grid gap-2">
            <li v-for="(item, index) in section.items" :key="item" class="flex items-center gap-3">
              <span class="inline-flex size-6 shrink-0 items-center justify-center rounded-full bg-z-blue-container font-mono text-z-xs font-heavy text-z-blue-on-container">{{ index + 1 }}</span>
              <span class="min-w-0 flex-1 rounded-z-lg bg-z-fill-quaternary px-3.5 py-3">
                <b class="block text-z-sm font-emphasis">{{ t(`guard.help.${section.id}.${item}.title`) }}</b>
                <span class="mt-0.5 block text-z-xs leading-5 text-z-text-secondary">{{ t(`guard.help.${section.id}.${item}.body`) }}</span>
              </span>
            </li>
          </ol>
          <div v-else class="grid gap-2.5" :class="(section.items?.length ?? 0) > 2 ? '' : 'sm:grid-cols-2'">
            <div v-for="item in section.items" :key="item" class="rounded-z-lg bg-z-fill-quaternary px-3.5 py-3">
              <b class="block text-z-sm font-emphasis">{{ t(`guard.help.${section.id}.${item}.title`) }}</b>
              <span class="mt-1 block text-z-xs leading-5 text-z-text-secondary">{{ t(`guard.help.${section.id}.${item}.body`) }}</span>
            </div>
          </div>
          <p v-if="section.note" class="mt-3 text-z-xs text-z-text-tertiary">
            {{ t(`guard.help.${section.id}.note`) }}
          </p>
        </ZCard>
      </template>
    </div>
  </div>
</template>

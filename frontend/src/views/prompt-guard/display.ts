import type { GuardHit, GuardPolicy } from '@/api/modules/claude'
import { useI18n } from 'vue-i18n'

type CatalogRule = GuardPolicy['rules'][number]
type TagType = 'default' | 'primary' | 'warning' | 'danger'

/** 上游拒绝码的展示：只有网络安全策略和内容策略属于策略拒绝，模型拒答只说明上游没有作答。 */
const UPSTREAM_TAGS: Record<string, TagType> = {
  cyber_policy: 'danger',
  content_policy_violation: 'primary',
  refusal: 'default',
}
export const UPSTREAM_POLICY_CODES = Object.keys(UPSTREAM_TAGS)

export function isPolicyRejection(code: string | undefined) {
  return code === 'cyber_policy' || code === 'content_policy_violation'
}

export function useGuardDisplay() {
  const { t, te } = useI18n({ useScope: 'global' })
  // 语言包关闭了回退且缺失键返回空串，必须先用 te 判断；内置规则新增而文案未补时回退显示 ID。
  function ruleName(id: string, rule?: Pick<CatalogRule, 'name' | 'source'>) {
    if (rule?.source === 'custom')
      return rule.name || id
    return te(`guardRule.${id}.name`)
      ? t(`guardRule.${id}.name`)
      : id
  }
  function ruleSummary(id: string, rule?: Pick<CatalogRule, 'summary' | 'source'>) {
    if (rule?.source === 'custom')
      return rule.summary ?? ''
    return te(`guardRule.${id}.summary`)
      ? t(`guardRule.${id}.summary`)
      : ''
  }
  function upstream(code: string) {
    return {
      type: UPSTREAM_TAGS[code] ?? 'default',
      label: te(`guard.upstream.${code}`)
        ? t(`guard.upstream.${code}`)
        : code,
    }
  }
  function protocolLabel(protocol: string | null | undefined) {
    return protocol === 'anthropic'
      ? 'Claude'
      : protocol === 'openai'
        ? 'Codex'
        : (protocol ?? '—')
  }
  return {
    ruleName,
    ruleSummary,
    upstream,
    protocolLabel,
  }
}

/**
 * 命中按规则去重后挑一条代表：非纯信号优先，其次本次计分最高；其余规则折叠成 `+N`。
 * 同一规则可能因来源或归一化视图重复出现，不能按命中条数计数。
 */
export function representativeHit(hits: GuardHit[]) {
  const best = new Map<string, GuardHit>()
  for (const hit of hits) {
    const current = best.get(hit.ruleId)
    if (!current || hit.effectiveWeight > current.effectiveWeight)
      best.set(hit.ruleId, hit)
  }
  const ranked = [
    ...best.values(),
  ].sort((a, b) =>
    Number(a.signalOnly) - Number(b.signalOnly) || b.effectiveWeight - a.effectiveWeight)
  return ranked.length
    ? { first: ranked[0]!, rest: ranked.length - 1 }
    : null
}

/** 规则标签颜色：参与决策的严格规则 danger，普通规则 warning，纯信号、仅观察或目录中已不存在的规则 default。 */
export function hitTagType(hit: GuardHit, rule: CatalogRule | undefined): TagType {
  if (!rule || hit.signalOnly || hit.observationOnly)
    return 'default'
  return rule.localTermination ? 'danger' : 'warning'
}

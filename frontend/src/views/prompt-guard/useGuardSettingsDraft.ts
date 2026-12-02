import type { GuardSettings } from '@/api/modules/claude'
import { computed, onScopeDispose, ref, shallowRef } from 'vue'
import { getGuardSettings, saveGuardSettings } from '@/api/modules/claude'
import { ApiError } from '@/api/request'
import { useRequestState } from '@/composables/useRequestState'

/**
 * 防护配置草稿，管理防护弹窗与规则管理页共用。
 * 两处保存的都是整份配置（规则启停也在 `disabledRules` 里），由 `configRevision` 防止覆盖他人修改；
 * 冲突时保留本地草稿，由用户对照服务端版本后重新加载。
 */
export function useGuardSettingsDraft() {
  const query = useRequestState()
  const mutation = useRequestState()
  const draft = ref<GuardSettings | null>(null)
  const baseline = shallowRef('')
  const conflict = shallowRef(false)
  const serverSettings = shallowRef<GuardSettings | null>(null)
  const dirty = computed(() => draft.value !== null && JSON.stringify(draft.value.config) !== baseline.value)

  function accept(settings: GuardSettings) {
    draft.value = settings
    baseline.value = JSON.stringify(settings.config)
    conflict.value = false
    serverSettings.value = null
  }
  async function load() {
    const id = query.start()
    try {
      const settings = await getGuardSettings({ signal: query.signal })
      if (query.isCurrent(id))
        accept(settings)
    }
    catch (cause) { query.fail(id, cause) }
    finally { query.finish(id) }
  }
  /** 保存成功返回服务端结果；失败（含 409 冲突）返回 null，错误由 `saveError` 呈现。 */
  async function save() {
    if (!draft.value || mutation.loading.value)
      return null
    const id = mutation.start()
    try {
      const result = await saveGuardSettings({ configRevision: draft.value.configRevision, config: draft.value.config })
      if (!mutation.isCurrent(id))
        return null
      accept(result)
      return result
    }
    catch (cause) {
      conflict.value = cause instanceof ApiError && cause.status === 409
      mutation.fail(id, cause)
      return null
    }
    finally { mutation.finish(id) }
  }
  // 撤销只回到最近一次加载或保存的配置，不请求服务端。
  function undo() {
    if (draft.value)
      draft.value.config = JSON.parse(baseline.value) as GuardSettings['config']
  }
  async function compare() {
    const id = query.start()
    try {
      const result = await getGuardSettings({ signal: query.signal })
      if (query.isCurrent(id))
        serverSettings.value = result
    }
    catch (cause) { query.fail(id, cause) }
    finally { query.finish(id) }
  }
  /** 冲突对照不展示草稿密钥或服务端秘密，只展示是否请求保留、清除或替换。 */
  function comparison(settings: GuardSettings) {
    const { reviewApiKey, ...config } = settings.config
    return JSON.stringify({
      ...config,
      keyChange: reviewApiKey === undefined
        ? 'keep'
        : reviewApiKey === ''
          ? 'clear'
          : 'replace',
    }, null, 2)
  }
  /** 复审 Key 只写不读：输入值只留在内存草稿中，关闭或卸载时清掉，不进入 URL 或浏览器存储。 */
  function clearSecret() {
    if (draft.value)
      draft.value.config.reviewApiKey = undefined
  }
  onScopeDispose(clearSecret)

  return {
    draft,
    dirty,
    conflict,
    serverSettings,
    loading: query.loading,
    error: query.error,
    saving: mutation.loading,
    saveError: mutation.error,
    load,
    save,
    undo,
    compare,
    comparison,
    clearSecret,
  }
}

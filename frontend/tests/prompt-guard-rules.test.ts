/* eslint test/no-import-node-test: off -- 使用 Node 内置测试，不引入额外测试运行器。 */
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'

const read = (path: string) => JSON.parse(readFileSync(new URL(path, import.meta.url), 'utf8'))
const builtinIds: string[] = read('../../backend/crates/gateway-host/src/prompt_guard/rules.json').map((rule: { Name: string }) => rule.Name)
const locales = ['zh-Hans', 'zh-Hant', 'en'] as const

// 语言包关闭了回退，缺键时界面只能退回显示规则 ID，因此每条内置规则在三种语言里都必须有名称和说明。
test('every builtin prompt guard rule has a name and summary in every locale', () => {
  for (const locale of locales) {
    const rules: Record<string, { name?: string, summary?: string }> = read(`../src/i18n/locales/${locale}/guardRules.json`).guardRule
    for (const id of builtinIds) {
      assert.ok(rules[id]?.name?.trim(), `${locale} is missing guardRule.${id}.name`)
      assert.ok(rules[id]?.summary?.trim(), `${locale} is missing guardRule.${id}.summary`)
    }
    assert.deepEqual(Object.keys(rules).sort(), [...builtinIds].sort(), `${locale} guardRule keys differ from rules.json`)
  }
})

test('rule examples only reference builtin rules', () => {
  const examples: Record<string, string[]> = read('../src/views/prompt-guard/ruleExamples.json')
  for (const id of Object.keys(examples))
    assert.ok(builtinIds.includes(id), `ruleExamples.json references unknown rule ${id}`)
})

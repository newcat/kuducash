// @vitest-environment node
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { ESLint } from 'eslint'
import { describe, expect, it } from 'vitest'

const uiRoot = fileURLToPath(new URL('..', import.meta.url))

describe('lint rules', () => {
  it('NFR-SECURITY-AC17: the lint rejects v-html, innerHTML, eval and new Function', async () => {
    const eslint = new ESLint({ cwd: uiRoot, ignore: false })
    const results = await eslint.lintFiles(['src/lint-fixtures/*'])
    const ruleIds = results.flatMap((r) => r.messages.map((m) => m.ruleId))
    expect(ruleIds).toEqual(
      expect.arrayContaining([
        'vue/no-v-html',
        'no-restricted-properties',
        'no-eval',
        'no-new-func',
        'no-restricted-globals',
        'no-restricted-syntax',
        'no-restricted-imports',
      ]),
    )
    expect(results.every((r) => r.errorCount >= 1)).toBe(true)
  }, 60_000)

  it('ADR 0005: every forbidden line of the fixture fails with the rule its comment names', async () => {
    const eslint = new ESLint({ cwd: uiRoot, ignore: false })
    const [result] = await eslint.lintFiles(['src/lint-fixtures/forbidden.ts'])
    const lines = readFileSync(`${uiRoot}src/lint-fixtures/forbidden.ts`, 'utf8').split('\n')
    const expected = lines.flatMap((text, i) => {
      const rule = /\/\/ expect: (\S+)/.exec(text)?.[1]
      return rule ? [`${String(i + 1)} ${rule}`] : []
    })
    const found = new Set(result?.messages.map((m) => `${String(m.line)} ${m.ruleId ?? ''}`))
    expect(expected.filter((e) => !found.has(e))).toEqual([])
  }, 60_000)
})

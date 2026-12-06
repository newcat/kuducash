// @vitest-environment node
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
})

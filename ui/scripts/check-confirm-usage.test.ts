// @vitest-environment node
import { spawnSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'

const script = fileURLToPath(new URL('./check-confirm-usage.mjs', import.meta.url))
const fixture = fileURLToPath(new URL('./fixtures/confirm', import.meta.url))

describe('confirm dialog usage', () => {
  it('UX-DESIGN-SYSTEM-AC13: only allowed files use OConfirmDialog', () => {
    const bad = spawnSync(process.execPath, [script, '--root', fixture], { encoding: 'utf8' })
    expect(bad.status).toBe(1)
    expect(bad.stderr).toContain('src/features/Rogue.vue')
    const real = spawnSync(process.execPath, [script], { encoding: 'utf8' })
    expect(real.stderr).toBe('')
    expect(real.status).toBe(0)
  })
})

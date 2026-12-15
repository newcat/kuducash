// @vitest-environment node
import { spawnSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'

const script = fileURLToPath(new URL('./check-styles.mjs', import.meta.url))
const fixture = fileURLToPath(new URL('./fixtures/styles', import.meta.url))

function run(root?: string) {
  const r = spawnSync(process.execPath, root ? [script, '--root', root] : [script], {
    encoding: 'utf8',
  })
  return { status: r.status, lines: (r.stdout + r.stderr).split('\n').filter((l) => l !== '') }
}

describe('style check', () => {
  it('UX-DESIGN-SYSTEM-AC3: literal colours, lengths and primitive tokens are rejected', () => {
    const r = run(fixture)
    expect(r.status).toBe(1)
    expect(r.lines).toHaveLength(4)
    expect(r.lines.join('\n')).toMatch(/OBad\.vue:7: literal colour #fff/)
    expect(r.lines.join('\n')).toMatch(/OBad\.vue:8: literal length 4px/)
    expect(r.lines.join('\n')).toMatch(/OBad\.vue:9: literal length 150ms/)
    expect(r.lines.join('\n')).toMatch(/OBad\.vue:10: primitive token --k-gray-100/)
    expect(r.lines.join('\n')).not.toMatch(/:11:/)
  })

  it('the real sources pass', () => {
    const r = run()
    expect(r.lines).toEqual([])
    expect(r.status).toBe(0)
  })
})

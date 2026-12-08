// @vitest-environment node
import { readdirSync, readFileSync } from 'node:fs'
import { join, relative } from 'node:path'
import { describe, expect, it } from 'vitest'
import { timedWaits } from './timing.mjs'

const root = new URL('..', import.meta.url).pathname

/** Test code: test files and the helpers they share. */
function testCode(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
    const p = join(dir, e.name)
    if (e.isDirectory()) return e.name === 'node_modules' ? [] : testCode(p)
    const helper = /(^|\/)src\/test\//.test(relative(root, p)) || e.name === 'testing.ts'
    return /\.test\.ts$/.test(e.name) || (helper && e.name.endsWith('.ts')) ? [p] : []
  })
}

describe('no timing in just check', () => {
  it('finds fixed waits and per-test time limits', () => {
    const code = [
      'await new Promise((r) => setTimeout(r, 250))',
      'await new Promise((resolve) => setTimeout(resolve, 50))',
      'await new Promise((r) => setTimeout(r, 0))',
      '  }, 15_000)',
      'it("x", async () => {}, 5000)',
      'vi.advanceTimersByTime(200)',
    ].join('\n')
    expect(timedWaits(code)).toEqual([1, 2, 4, 5])
  })

  it('NFR-PERFORMANCE-AC6: no test waits a fixed time or sets its own time limit', () => {
    const found = testCode(join(root, 'src')).flatMap((p) =>
      timedWaits(readFileSync(p, 'utf8')).map((line) => `${relative(root, p)}:${String(line)}`),
    )
    expect(found).toEqual([])
  })
})

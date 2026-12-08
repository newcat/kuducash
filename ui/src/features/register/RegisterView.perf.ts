/**
 * @vitest-environment jsdom
 *
 * Scale checks of the register, run by `just perf`, not by `just check` (NFR-PERFORMANCE
 * 4.1, the maintainer's choice in M7b): they count rows and pages, at 100,000 rows.
 */
import { cleanup } from '@testing-library/vue'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { stubLayout } from '@/test/shell'
import { bodyRows, entry, grid, handlers, open } from './testing'

describe('RegisterView at scale', () => {
  let restore: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    restore = stubLayout()
  })
  afterEach(() => {
    cleanup()
    restore()
  })

  it('FEAT-REGISTER-AC26: a 100,000-row register renders a bounded number of rows and fetches the first pages only', async () => {
    const total = 100_000
    const { client } = await open(
      '/accounts/checking',
      handlers((offset, limit) => ({
        total,
        rows: Array.from({ length: Math.min(limit, total - offset) }, (_, i) =>
          entry(`t${String(offset + i)}`),
        ),
      })),
    )
    expect(grid().getAttribute('aria-rowcount')).toBe(String(total + 1))
    expect(bodyRows().length).toBeLessThanOrEqual(40)
    const offsets = client.calls
      .filter((c) => c.name === 'register_page')
      .map((c) => (c.request as { offset: number }).offset)
    expect(new Set(offsets)).toEqual(new Set([0, 200]))
  })
})

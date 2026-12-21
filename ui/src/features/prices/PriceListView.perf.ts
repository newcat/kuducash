/**
 * @vitest-environment jsdom
 *
 * Scale check of the price list, run by `just perf`, not by `just check` (NFR-PERFORMANCE 4.1):
 * 7,300 prices (20 years of daily rates) render a bounded number of rows, and no request asks
 * for more than 500 (FEAT-PRICES-AC13).
 */
import { cleanup, screen, within } from '@testing-library/vue'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { EUR, mountShell, settle, stubLayout } from '@/test/shell'
import { NO_LOOKUP, VWCE, ac1Rows, listRow, price, pricesBook } from './testing'

describe('the price list at scale', () => {
  let restore: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    restore = stubLayout()
  })
  afterEach(() => {
    cleanup()
    restore()
  })

  it('FEAT-PRICES-AC13: 7,300 prices render a bounded number of rows in small requests', async () => {
    const total = 7_300
    const all = Array.from({ length: total }, (_, i) =>
      listRow(price(`p${String(i)}`, VWCE, EUR, '2026-12-01', '98.41')),
    )
    const book = pricesBook({
      over: {
        price_list: (r) => ({
          total,
          offset: r.offset,
          lookup: NO_LOOKUP,
          rows: all.slice(r.offset, r.offset + r.limit),
        }),
        price_update_row: () => ac1Rows()[0]!,
      },
    })
    const { client } = await mountShell({ path: `/prices/${VWCE}`, handlers: book.handlers })
    await settle()
    const started = performance.now()
    const grid = screen.getByRole('grid')
    expect(grid.getAttribute('aria-rowcount')).toBe(String(total + 1))
    expect(within(grid).getAllByRole('row').length).toBeLessThanOrEqual(60)
    const limits = client.calls
      .filter((c) => c.name === 'price_list')
      .map((c) => (c.request as { limit: number }).limit)
    expect(Math.max(...limits)).toBeLessThanOrEqual(500)
    console.log(
      `price list of ${String(total)} shown in ${String(Math.round(performance.now() - started))} ms`,
    )
  })
})

/**
 * @vitest-environment jsdom
 *
 * Scale check of the review table, run by `just perf`, not by `just check` (NFR-PERFORMANCE
 * 4.1): 10,000 lines render a bounded number of rows and fetch the first pages only
 * (FEAT-IMPORT-BANK, Large data).
 */
import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { mountShell, openBookHandlers, settle, stubLayout } from '@/test/shell'
import { aLine, fakeStatement, statementHandlers } from './testing'

describe('the review table at scale', () => {
  let restore: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    restore = stubLayout()
  })
  afterEach(() => {
    cleanup()
    restore()
  })

  it('FEAT-IMPORT-BANK: 10,000 lines render a bounded number of rows and fetch the first pages only', async () => {
    const total = 10_000
    const fake = fakeStatement(
      Array.from({ length: total }, (_, id) =>
        aLine({
          id,
          description: `Line ${String(id)}`,
          category: id % 2 === 0 ? 'groceries' : null,
        }),
      ),
    )
    const { client } = await mountShell({
      mode: 'desktop',
      path: '/accounts/checking/import',
      handlers: openBookHandlers(
        statementHandlers({
          statement_open: () => ({ kind: 'review', summary: fake.summary(), csv: null }),
          ...fake.handlers,
        }),
      ),
      platform: { chooseStatementFile: () => Promise.resolve('/home/me/big.xml') },
    })
    await settle()
    const started = performance.now()
    await userEvent.click(screen.getByRole('button', { name: 'Choose file…' }))
    await settle()
    const grid = screen.getByRole('grid', { name: 'Statement lines' })
    expect(grid.getAttribute('aria-rowcount')).toBe(String(total + 1))
    const body = within(grid).getAllByRole('row').slice(1)
    expect(body.length).toBeLessThanOrEqual(40)
    const offsets = client.calls
      .filter((c) => c.name === 'statement_lines')
      .map((c) => (c.request as { offset: number }).offset)
    expect(new Set(offsets)).toEqual(new Set([0, 200]))
    console.log(
      `review of ${String(total)} lines shown in ${String(Math.round(performance.now() - started))} ms`,
    )
  })
})

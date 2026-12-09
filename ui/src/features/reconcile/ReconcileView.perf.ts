/**
 * @vitest-environment jsdom
 *
 * Scale checks of the reconcile view, run by `just perf`, not by `just check` (NFR-PERFORMANCE
 * 4.1): they count rows and pages, at 5,000 unreconciled transactions (FEAT-RECONCILE-AC15).
 */
import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import type { CommittedDto, TransactionDto } from '@/api/generated/types'
import type { MockHandlers } from '@/api/mock'
import { mountShell, settle, stubLayout } from '@/test/shell'
import { reconcileBook, type FakeRow } from './testing'

describe('ReconcileView at scale', () => {
  let restore: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    restore = stubLayout()
  })
  afterEach(() => {
    cleanup()
    restore()
  })

  it('FEAT-RECONCILE-AC15: 5,000 rows render a bounded number of rows and fetch the first pages only; a tick flips the box before the request resolves', async () => {
    const total = 5_000
    const rows: FakeRow[] = Array.from({ length: total }, (_, i) => ({
      id: `t${String(i)}`,
      amount: '-1.00',
      date: '2026-11-01',
      desc: `Row ${String(i)}`,
      ticked: false,
    }))
    const book = reconcileBook({ rows })
    let release: () => void = () => undefined
    const original = book.handlers.set_cleared as NonNullable<MockHandlers['set_cleared']>
    book.handlers.set_cleared = (r) =>
      new Promise<CommittedDto<TransactionDto[]>>((resolve) => {
        release = () => {
          resolve(original(r))
        }
      })
    const { client } = await mountShell({
      path: '/accounts/checking/reconcile',
      handlers: book.handlers,
    })
    await settle()
    const grid = screen.getByRole('grid')
    expect(grid.getAttribute('aria-rowcount')).toBe(String(total + 1))
    const body = within(grid).getAllByRole('row').slice(1)
    expect(body.length).toBeLessThanOrEqual(40)
    const offsets = client.calls
      .filter((c) => c.name === 'reconcile_page')
      .map((c) => (c.request as { offset: number }).offset)
    expect(new Set(offsets)).toEqual(new Set([0, 200]))

    const box = within(grid).getByRole('checkbox', { name: 'Row 0' })
    await userEvent.click(box)
    expect(box.getAttribute('aria-checked')).toBe('true')
    release()
    await settle()
  })
})

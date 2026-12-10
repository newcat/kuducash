import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { EUR, failWith, mountShell, settle, stubLayout } from '@/test/shell'
import { useCommandRegistry } from '@/commands/registry'
import { VWCE, ac1Rows, listRow, price, pricesBook } from './testing'

vi.mock('@/api/queries', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/api/queries')>()),
  localToday: () => '2026-12-09',
}))

let restore: () => void = () => undefined
beforeEach(() => {
  localStorage.clear()
  restore = stubLayout()
})
afterEach(() => {
  cleanup()
  restore()
})

const rows = [
  listRow(price('p3', VWCE, EUR, '2026-12-08', '98.41', 'user'), { used: true }),
  listRow(price('p2', VWCE, EUR, '2026-12-01', '97.10', 'transaction'), { go_to_account: 'a-brk' }),
  listRow(price('p1', VWCE, EUR, '2026-11-01', '95.00', 'import')),
]

async function open(over = {}) {
  const book = pricesBook({
    over: {
      price_list: (r) => ({
        total: rows.length,
        offset: r.offset,
        rows: rows.slice(r.offset, r.offset + r.limit),
      }),
      price_update_row: () => ac1Rows()[0]!,
      delete_price: () => ({
        seq: 20,
        summary: { key: 'history.delete_price', params: {} },
        value: null,
      }),
      ...over,
    },
  })
  const m = await mountShell({ path: `/prices/${VWCE}`, handlers: book.handlers })
  await settle()
  return m
}
const table = () => screen.getByRole('grid')

describe('Price list', () => {
  it('FEAT-PRICES-AC8: lists date, price and source, with Used on the used price', async () => {
    await open()
    const t = within(table())
    expect(t.getAllByRole('row').length).toBeGreaterThanOrEqual(4)
    expect(t.getByText('Used')).toBeTruthy()
    expect(t.getByText('Imported')).toBeTruthy()
  })

  it('FEAT-PRICES-AC9: Delete removes the selected price at once and offers undo', async () => {
    const m = await open()
    await userEvent.click(within(table()).getAllByRole('gridcell')[1] as HTMLElement)
    await userEvent.keyboard('{Delete}')
    await settle()
    expect(m.client.calls.find((c) => c.name === 'delete_price')?.request).toEqual({ id: 'p3' })
    expect(screen.getAllByText(/Deleted the price of/).length).toBeGreaterThan(0)
  })

  it('FEAT-PRICES-AC11: a Transaction price offers Go to transaction, not edit or delete', async () => {
    await open()
    await userEvent.click(
      within(within(table()).getAllByRole('row')[2] as HTMLElement).getAllByRole(
        'gridcell',
      )[1] as HTMLElement,
    )
    const reg = useCommandRegistry()
    expect(reg.byId('price.goToTransaction')?.available()).toBe(true)
    expect(reg.byId('price.edit')?.available()).toBe(false)
    expect(reg.byId('price.delete')?.available()).toBe(false)
  })

  it('FEAT-PRICES-AC13: an empty list offers Add price', async () => {
    await open({ price_list: () => ({ total: 0, offset: 0, rows: [] }) })
    expect(screen.getByText(/No prices for/)).toBeTruthy()
    expect(screen.getAllByRole('button', { name: 'Add price' }).length).toBeGreaterThan(0)
  })

  it('an unknown commodity shows the not-found page', async () => {
    await open({ price_list: failWith('app.not_found') })
    expect(screen.getByRole('heading', { name: /not found|Page not found/i })).toBeTruthy()
  })
})

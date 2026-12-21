import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { EUR, failWith, mountShell, settle, stubLayout } from '@/test/shell'
import { useCommandRegistry } from '@/commands/registry'
import { BANK_ROW } from '../price-providers/testing'
import { resetToasts } from '@/design-system/components/toast'
import { NO_LOOKUP, USD, VWCE, ac1Rows, listRow, price, pricesBook } from './testing'

vi.mock('@/api/queries', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/api/queries')>()),
  localToday: () => '2026-12-09',
}))

let restore: () => void = () => undefined
beforeEach(() => {
  localStorage.clear()
  resetToasts()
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

/** AC8's list of USD: Transaction, User and Import prices on one date, and EUR→USD 1.087. */
const usdRows = [
  listRow(price('u1', USD, EUR, '2026-12-07', '0.93', 'user'), { used: true }),
  listRow(price('u2', USD, EUR, '2026-12-07', '0.92', 'transaction'), { go_to_account: 'a-us' }),
  listRow(price('u3', USD, EUR, '2026-12-07', '0.91', 'import')),
  listRow(price('u4', EUR, USD, '2026-12-01', '1.087', 'user'), { inverse: true }),
]

async function open(over = {}, path = `/prices/${VWCE}`) {
  const book = pricesBook({
    over: {
      price_list: (r) => ({
        total: rows.length,
        offset: r.offset,
        lookup: NO_LOOKUP,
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
  const m = await mountShell({ path, handlers: book.handlers })
  await settle()
  return m
}
const table = () => screen.getByRole('grid')

describe('Price list', () => {
  it('FEAT-PRICES-AC8: lists all four prices newest first with sources, the inverse one as recorded, and Used', async () => {
    await open(
      {
        price_list: (r: { offset: number }) => ({
          total: usdRows.length,
          offset: r.offset,
          rows: usdRows,
        }),
      },
      `/prices/${USD}`,
    )
    const body = within(table())
      .getAllByRole('row')
      .slice(1)
      .map((r) => r.textContent)
    expect(body).toHaveLength(4)
    expect(body[0]).toContain('1 USD = 0.93 EUR')
    expect(body[0]).toContain('Entered by you')
    expect(body[0]).toContain('Used')
    expect(body[1]).toContain('From a transaction')
    expect(body[2]).toContain('Imported')
    expect(body[3]).toContain('1 EUR = 1.087 USD')
    expect(body.filter((t) => t.includes('Used'))).toHaveLength(1)
  })

  it('FEAT-PRICES-AC11: Delete removes the selected price at once and offers undo', async () => {
    const m = await open()
    await userEvent.click(within(table()).getAllByRole('gridcell')[1] as HTMLElement)
    await userEvent.keyboard('{Delete}')
    await settle()
    expect(m.client.calls.find((c) => c.name === 'delete_price')?.request).toEqual({ id: 'p3' })
    expect(screen.getAllByText(/Deleted the price of/).length).toBeGreaterThan(0)
  })

  it('a failed delete says why and offers no undo', async () => {
    await open({ delete_price: failWith('app.not_found') })
    await userEvent.click(within(table()).getAllByRole('gridcell')[1] as HTMLElement)
    await userEvent.keyboard('{Delete}')
    await settle()
    expect(screen.queryByText(/Deleted the price of/)).toBeNull()
    expect(screen.getAllByText(/no longer exists/).length).toBeGreaterThan(0)
  })

  it('FEAT-PRICES-AC9: a Transaction price offers Go to transaction, not edit or delete', async () => {
    await open()
    await userEvent.click(
      within(within(table()).getAllByRole('row')[2] as HTMLElement).getAllByRole(
        'gridcell',
      )[1] as HTMLElement,
    )
    const reg = useCommandRegistry()
    expect(reg.byId('price.goToTransaction')?.available()).toBe(true)
    expect(reg.byId('price.history')?.available()).toBe(true)
    expect(reg.byId('price.edit')?.available()).toBe(false)
    expect(reg.byId('price.delete')?.available()).toBe(false)
  })

  it('an empty list offers Add price', async () => {
    await open({ price_list: () => ({ total: 0, offset: 0, rows: [] }) })
    expect(screen.getByText(/No prices for/)).toBeTruthy()
    expect(screen.getAllByRole('button', { name: 'Add price' }).length).toBeGreaterThan(0)
  })

  it('with Show only prices I entered and none of them, the empty list says so', async () => {
    await open({
      price_list: (r: { user_only: boolean; offset: number }) =>
        r.user_only
          ? { total: 0, offset: 0, rows: [] }
          : { total: rows.length, offset: r.offset, rows },
    })
    await userEvent.click(screen.getByRole('button', { name: 'More actions' }))
    await userEvent.click(
      screen.getByRole('menuitemcheckbox', { name: 'Show only prices I entered' }),
    )
    await settle()
    expect(screen.getByText(/You haven't entered any prices for VWCE/)).toBeTruthy()
  })

  it('FEAT-PRICES-AC17: an id that is no commodity of the book shows the not-found page', async () => {
    await open({ price_list: failWith('api.invalid_request') }, '/prices/not-a-uuid')
    expect(screen.getByRole('heading', { name: /not found|Page not found/i })).toBeTruthy()
  })

  it('an unknown commodity shows the not-found page', async () => {
    await open({ price_list: failWith('app.not_found') })
    expect(screen.getByRole('heading', { name: /not found|Page not found/i })).toBeTruthy()
  })

  it('FEAT-PRICE-PROVIDERS-AC6: the Online price edit is one undoable step; Mod+Z undoes it', async () => {
    let saved = false
    const m = await open({
      price_list: (r: { offset: number; limit: number }) => ({
        total: rows.length,
        offset: r.offset,
        lookup: { ...NO_LOOKUP, any_providers: true },
        rows: rows.slice(r.offset, r.offset + r.limit),
      }),
      list_price_providers: () => [BANK_ROW],
      set_price_lookup: () => {
        saved = true
        return { seq: 40, value: {} }
      },
      peek_undo: () =>
        saved
          ? {
              seq: 40,
              command: 'set_price_lookup',
              summary: { key: 'history.set_price_lookup', params: { symbol: 'VWCE' } },
            }
          : null,
      undo: () => ({ seq: 41, value: { key: 'history.undo', params: {} } }),
    })
    const reg = useCommandRegistry()
    expect(reg.byId('commodity.editOnlinePrice')?.available()).toBe(true)
    await userEvent.click(screen.getByRole('button', { name: 'Edit…' }))
    await settle()
    await userEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Save' }))
    await settle()
    expect(m.client.calls.filter((c) => c.name === 'set_price_lookup')).toHaveLength(1)
    ;(document.activeElement as HTMLElement).blur()
    await userEvent.keyboard('{Control>}z{/Control}')
    await settle()
    expect(m.client.calls.filter((c) => c.name === 'undo')).toHaveLength(1)
  })

  it('Edit online price… from the command palette opens the dialog', async () => {
    await open({
      price_list: (r: { offset: number; limit: number }) => ({
        total: rows.length,
        offset: r.offset,
        lookup: { ...NO_LOOKUP, any_providers: true },
        rows: rows.slice(r.offset, r.offset + r.limit),
      }),
      list_price_providers: () => [BANK_ROW],
    })
    void useCommandRegistry().byId('commodity.editOnlinePrice')?.run()
    await settle()
    expect(screen.getByRole('dialog', { name: 'Edit online price' })).toBeTruthy()
  })
})

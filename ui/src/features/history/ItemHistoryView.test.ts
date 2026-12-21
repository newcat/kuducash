import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { KuduCashError } from '@/api/errors'
import type {
  AccountDto,
  ChangeViewDto,
  CommodityDto,
  HistoryItemRequest,
  ItemHistoryDto,
  TransactionDto,
} from '@/api/generated/types'
import type { MockHandlers } from '@/api/mock'
import { ACCOUNTS, EUR, mountShell, settle, stubLayout } from '@/test/shell'
import { createdTransaction, historyHandlers, historyRow } from './testing'

const created = createdTransaction('t1', 'REWE Markt', {
  splits: [
    ['groceries', '42.50', '42.50'],
    ['checking', '-42.50', '-42.50'],
  ],
})
const txnState = (c: ChangeViewDto): TransactionDto => (c.after as { state: TransactionDto }).state
const v1 = txnState(created)
const v2: TransactionDto = {
  ...v1,
  splits: v1.splits.map((s) => {
    const amount = s.value.startsWith('-') ? '-45.00' : '45.00'
    return { ...s, value: amount, amount }
  }),
}
const changed: ChangeViewDto = {
  entity: { kind: 'transaction', id: 't1' },
  before: { entity: 'transaction', state: v1 },
  after: { entity: 'transaction', state: v2 },
  derived_from: null,
  before_shown: created.after_shown,
  after_shown: v2.splits.map((s) => ({ split: s.id, amount: s.amount })),
}

function item(o: Partial<ItemHistoryDto> = {}): ItemHistoryDto {
  return {
    state: { entity: 'transaction', state: v2 },
    deleted_at: null,
    entries: [
      {
        row: historyRow(3, {
          command: 'update_transaction',
          summary: { key: 'history.update_transaction', params: { description: 'REWE Markt' } },
        }),
        changes: [changed],
      },
      {
        row: historyRow(2, {
          summary: { key: 'history.create_transaction', params: { description: 'REWE Markt' } },
        }),
        changes: [created],
      },
    ],
    complete: true,
    more: false,
    deleted: [],
    ...o,
  }
}

function handlers(
  answer: (r: HistoryItemRequest) => ItemHistoryDto,
  over: MockHandlers = {},
): MockHandlers {
  return historyHandlers(() => [], { history_item: answer, ...over })
}

async function open(path: string, h: MockHandlers) {
  const mounted = await mountShell({ path, handlers: h })
  await settle()
  return mounted
}

/** The visible text of an element, without screen-reader-only parts. */
function visible(el: Element): string {
  const copy = el.cloneNode(true) as Element
  copy.querySelectorAll('.k-visually-hidden').forEach((e) => {
    e.remove()
  })
  return copy.textContent.replace(/[  ]/g, ' ').replace(/\s+/g, ' ').trim()
}

const entries = () => [...document.querySelectorAll('.item-entry')]

describe('ItemHistoryView', () => {
  let restore: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    restore = stubLayout()
  })
  afterEach(() => {
    cleanup()
    restore()
  })

  it("FEAT-HISTORY-AC2: History of 'REWE Markt' with two entries, the newer with 42.50 struck through and 45.00, and Go to transaction", async () => {
    const { client } = await open(
      '/history/transactions/t1',
      handlers(() => item()),
    )
    expect(screen.getByRole('heading', { level: 1 }).textContent).toBe("History of 'REWE Markt'")
    expect(entries()).toHaveLength(2)
    const newer = entries()[0] as HTMLElement
    const struck = [...newer.querySelectorAll('del')].map((d) => visible(d))
    expect(struck).toEqual(['Spent €42.50', 'Money out €42.50'])
    expect(visible(newer)).toContain('Spent €45.00')
    expect(newer.textContent).toContain('was Spent €42.50, now Spent €45.00')
    const older = entries()[1] as HTMLElement
    expect(visible(older)).toContain('Created')
    expect(visible(older)).toContain('Date')
    const request = client.calls.find((c) => c.name === 'history_item')?.request
    expect(request).toMatchObject({ entity: { kind: 'transaction', id: 't1' }, limit: 100 })

    // The register of the first account that isn't a category, with the row selected.
    expect(screen.getByRole('link', { name: 'Go to transaction' }).getAttribute('href')).toBe(
      '/accounts/checking/transactions/t1',
    )
  })

  it("FEAT-HISTORY-AC3: a deleted transaction says 'This transaction was deleted on {date}.', has no Go to link, and lists four entries", async () => {
    const deletedAt = '2026-12-05T12:00:00Z'
    const del: ChangeViewDto = { ...changed, before: changed.after, after: null }
    const rows = [
      historyRow(5, {
        command: 'delete_transaction',
        summary: { key: 'history.delete_transaction', params: { description: 'REWE Markt' } },
      }),
      historyRow(4, {
        command: 'void_transaction',
        summary: { key: 'history.void_transaction', params: { description: 'REWE Markt' } },
      }),
    ]
    const voided: ChangeViewDto = {
      ...changed,
      before: changed.after,
      after: {
        entity: 'transaction',
        state: { ...v2, void: { reason: 'Duplicate', voided_at: deletedAt, originals: [] } },
      },
    }
    await open(
      '/history/transactions/t1',
      handlers(() =>
        item({
          deleted_at: deletedAt,
          entries: [
            { row: rows[0]!, changes: [del] },
            { row: rows[1]!, changes: [voided] },
            ...item().entries,
          ],
        }),
      ),
    )
    expect(screen.getByText('This transaction was deleted on Dec 5, 2026.')).toBeTruthy()
    expect(screen.queryByRole('link', { name: 'Go to transaction' })).toBeNull()
    expect(entries()).toHaveLength(4)
    expect(visible(entries()[0] as HTMLElement)).toContain('Deleted')
    expect(visible(entries()[1] as HTMLElement)).toMatch(/Voided\s*No → Yes/)
    expect(visible(entries()[1] as HTMLElement)).toContain('Duplicate')
  })

  it('FEAT-HISTORY-AC8: an account history has Show changes to its transactions, opening /history?account=<id>', async () => {
    const groceries = ACCOUNTS.find((a) => a.id === 'groceries') as AccountDto
    const food = { ...groceries, name: 'Food', parent: null }
    const renamed: ChangeViewDto = {
      entity: { kind: 'account', id: 'groceries' },
      before: { entity: 'account', state: food },
      after: { entity: 'account', state: { ...food, name: 'Groceries' } },
      derived_from: null,
      before_shown: [],
      after_shown: [],
    }
    const { router } = await open(
      '/history/accounts/groceries',
      handlers(() => ({
        state: { entity: 'account', state: groceries },
        deleted_at: null,
        entries: [
          {
            row: historyRow(4, {
              command: 'rename_account',
              summary: {
                key: 'history.rename_account',
                params: { old: 'Food', name: 'Groceries' },
              },
            }),
            changes: [renamed],
          },
        ],
        complete: false,
        more: false,
        deleted: [],
      })),
    )
    expect(screen.getByRole('heading', { level: 1 }).textContent).toBe("History of 'Groceries'")
    expect(visible(entries()[0] as HTMLElement)).toMatch(/Name\s*Food → Groceries/)
    expect(screen.getByRole('link', { name: 'Go to account' })).toBeTruthy()
    await userEvent.click(screen.getByRole('link', { name: 'Show changes to its transactions' }))
    await settle()
    expect(router.currentRoute.value.fullPath).toBe('/history?account=groceries')
  })

  it("FEAT-HISTORY-AC16: an incomplete history ends with 'Older changes were removed on {date}.'", async () => {
    await open(
      '/history/transactions/t1',
      handlers(() => item({ complete: false, entries: item().entries.slice(0, 1) }), {
        history_floor: () => ({ before: '2026-12-01', removed_at: '2026-12-09T10:00:00Z' }),
      }),
    )
    expect(screen.getByText('Older changes were removed on Dec 9, 2026.')).toBeTruthy()
  })

  it('FEAT-HISTORY-AC21: an unknown id shows not found with a link to Overview', async () => {
    await open(
      '/history/transactions/nope',
      handlers(() => {
        throw new KuduCashError('app.not_found')
      }),
    )
    expect(screen.getByRole('heading', { level: 1 }).textContent).toBe('Not found')
    expect(screen.getByRole('link', { name: 'Go to Overview' })).toBeTruthy()
  })

  it("selecting an entry's summary opens the whole entry", async () => {
    const { router } = await open(
      '/history/transactions/t1',
      handlers(() => item()),
    )
    const newer = entries()[0] as HTMLElement
    await userEvent.click(
      within(newer).getByRole('link', { name: "Changed transaction 'REWE Markt'" }),
    )
    await settle()
    expect(router.currentRoute.value.path).toBe('/history/entries/3')
  })

  it("a price history is titled 'History of the {commodity} price on {date}'", async () => {
    const usd: CommodityDto = {
      id: 'c-usd',
      namespace: 'CURRENCY',
      symbol: 'USD',
      name: 'US Dollar',
      scale: 2,
      is_currency: true,
      isin: null,
      price_provider: null,
      provider_params: [],
    }
    const price = {
      id: 'p1',
      commodity: usd.id,
      currency: EUR,
      date: '2026-12-01',
      value: '0.92',
      source: 'user' as const,
      transaction: null,
      entered_at: '2026-12-01T09:00:00Z',
    }
    await open(
      '/history/prices/p1',
      handlers(
        () => ({
          state: { entity: 'price', state: price },
          deleted_at: null,
          entries: [
            {
              row: historyRow(6, {
                command: 'set_price',
                summary: { key: 'history.set_price', params: {} },
              }),
              changes: [
                {
                  entity: { kind: 'price', id: 'p1' },
                  before: null,
                  after: { entity: 'price', state: price },
                  derived_from: null,
                  before_shown: [],
                  after_shown: [],
                },
              ],
            },
          ],
          complete: true,
          more: false,
          deleted: [],
        }),
        {
          list_commodities: () => ({
            total: 2,
            offset: 0,
            rows: [
              {
                id: EUR,
                namespace: 'CURRENCY',
                symbol: 'EUR',
                name: 'Euro',
                scale: 2,
                is_currency: true,
                isin: null,
                price_provider: null,
                provider_params: [],
              },
              usd,
            ],
          }),
        },
      ),
    )
    expect(screen.getByRole('heading', { level: 1 }).textContent).toBe(
      'History of the USD price on Dec 1, 2026',
    )
    expect(screen.getByRole('link', { name: 'Go to price' }).getAttribute('href')).toBe(
      '/prices/c-usd',
    )
  })

  it('older entries load in pages of 100 with before_seq', async () => {
    const page = (before: number | null): ItemHistoryDto =>
      before === null
        ? item({ entries: item().entries.slice(0, 1), more: true, complete: false })
        : item({ entries: item().entries.slice(1), more: false, complete: true })
    const { client } = await open(
      '/history/transactions/t1',
      handlers((r) => page(r.before_seq)),
    )
    expect(entries()).toHaveLength(1)
    await userEvent.click(screen.getByRole('button', { name: 'Show older changes' }))
    await settle()
    expect(entries()).toHaveLength(2)
    const calls = client.calls
      .filter((c) => c.name === 'history_item')
      .map((c) => (c.request as HistoryItemRequest).before_seq)
    expect(calls).toEqual([null, 3])
  })
})

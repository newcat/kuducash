import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import type {
  ChangeViewDto,
  CommodityDto,
  EntryHeaderDto,
  HistoryEntryChangesRequest,
} from '@/api/generated/types'
import type { MockHandlers } from '@/api/mock'
import { PREFS_KEY } from '@/stores/prefs'
import { EUR, mountShell, settle, stubLayout } from '@/test/shell'
import { aReport } from '@/features/import-gnucash/testing'
import { createdTransaction, creation, entryHandlers, historyRow } from './testing'

const USD: CommodityDto = {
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

function header(seq: number, o: Partial<EntryHeaderDto> = {}, row = {}): EntryHeaderDto {
  return {
    row: historyRow(seq, row),
    target_exists: false,
    counts: [{ entity: 'transaction', added: 1, changed: 0, removed: 0 }],
    ...o,
  }
}

async function open(path: string, h: MockHandlers) {
  const mounted = await mountShell({ path, handlers: h })
  await settle()
  return mounted
}

const changeCalls = (client: { calls: { name: string; request: unknown }[] }) =>
  client.calls
    .filter((c) => c.name === 'history_entry_changes')
    .map((c) => c.request as HistoryEntryChangesRequest)

describe('EntryView', () => {
  let restore: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    restore = stubLayout()
  })
  afterEach(() => {
    cleanup()
    restore()
  })

  it('FEAT-HISTORY-AC10: the derived price is under "Exchange rate saved from this transaction", showing 1 USD = €0.92', async () => {
    const transfer = createdTransaction('t1', 'To savings', {
      currency: USD.id,
      splits: [
        ['savings', '1000.00', '920.00'],
        ['checking', '-1000.00', '-1000.00'],
      ],
    })
    const price: ChangeViewDto = {
      entity: { kind: 'price', id: 'p1' },
      before: null,
      after: {
        entity: 'price',
        state: {
          id: 'p1',
          commodity: USD.id,
          currency: EUR,
          date: '2026-12-01',
          value: '0.92',
          source: 'transaction',
          transaction: 't1',
          entered_at: '2026-12-01T09:00:00Z',
        },
      },
      derived_from: 't1',
      before_shown: [],
      after_shown: [],
    }
    await open(
      '/history/entries/7',
      entryHandlers(header(7), [transfer, price], {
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
            USD,
          ],
        }),
      }),
    )
    const block = screen
      .getByRole('heading', { name: 'To savings' })
      .closest('.change-block') as HTMLElement
    const derived = within(block).getByText('Exchange rate saved from this transaction')
    const section = derived.closest('.change-block__derived') as HTMLElement
    expect(section.textContent.replace(/\s/g, ' ')).toContain('1 USD = €0.92')
  })

  it('FEAT-HISTORY-AC11: 2,000 changes show "2,000 transactions added", at most 100 collapsed blocks, and more on scroll; no request asks for more than 100', async () => {
    const changes = Array.from({ length: 2000 }, (_, i) =>
      createdTransaction(`t${String(i)}`, `Imported ${String(i)}`),
    )
    const { client } = await open(
      '/history/entries/9',
      entryHandlers(
        header(
          9,
          { counts: [{ entity: 'transaction', added: 2000, changed: 0, removed: 0 }] },
          {
            change_count: 2000,
            command: 'import_gnucash',
            origin: 'import:gnucash',
            summary: { key: 'history.create_transactions', params: { count: '2000' } },
          },
        ),
        changes,
      ),
    )
    expect(screen.getByText('2,000 transactions added')).toBeTruthy()
    const blocks = () => document.querySelectorAll('.change-block')
    expect(blocks()).toHaveLength(100)
    // Collapsed: the field details aren't shown until a block is expanded.
    expect(document.querySelectorAll('.field-changes')).toHaveLength(0)
    const toggle = within(blocks()[0] as HTMLElement).getByRole('button', { name: /Show details/ })
    expect(toggle.getAttribute('aria-expanded')).toBe('false')
    await userEvent.click(toggle)
    expect(document.querySelectorAll('.field-changes').length).toBeGreaterThan(0)

    await userEvent.click(screen.getByRole('button', { name: 'Show more changes' }))
    await settle()
    expect(blocks()).toHaveLength(200)
    const calls = changeCalls(client)
    expect(calls.map((c) => c.offset)).toEqual([0, 100])
    expect(calls.every((c) => c.limit <= 100)).toBe(true)
  })

  it('FEAT-HISTORY-AC12: an audit entry reads "This is a change to the book file itself…" with no field changes', async () => {
    await open(
      '/history/entries/4',
      entryHandlers(
        header(
          4,
          { counts: [] },
          {
            kind: 'audit',
            command: 'change_passphrase',
            change_count: 0,
            summary: { key: 'history.change_passphrase', params: {} },
          },
        ),
        [],
      ),
    )
    expect(screen.getByRole('heading', { level: 1 }).textContent).toBe('Passphrase changed')
    expect(
      screen.getByText(
        "This is a change to the book file itself. It isn't kept in a form that can be undone.",
      ),
    ).toBeTruthy()
    expect(document.querySelectorAll('.change-block')).toHaveLength(0)
  })

  it('an undo entry links to the original change while it exists', async () => {
    const undo = (exists: boolean) =>
      header(
        5,
        { target_exists: exists },
        {
          kind: 'undo',
          command: 'undo',
          target: 3,
          summary: {
            key: 'history.undo',
            params: { description: 'REWE Markt', target_key: 'history.create_transaction' },
          },
        },
      )
    const { router } = await open('/history/entries/5', entryHandlers(undo(true), []))
    expect(screen.getByRole('heading', { level: 1 }).textContent).toBe(
      "Undid: Added transaction 'REWE Markt'",
    )
    await userEvent.click(screen.getByRole('link', { name: 'Show the original change' }))
    await settle()
    expect(router.currentRoute.value.path).toBe('/history/entries/3')
    cleanup()
    await open('/history/entries/5', entryHandlers(undo(false), []))
    expect(screen.queryByRole('link', { name: 'Show the original change' })).toBeNull()
  })

  it('expert mode shows kind, #seq, command and origin under the title', async () => {
    localStorage.setItem(PREFS_KEY, JSON.stringify({ expert: true }))
    await open('/history/entries/2', entryHandlers(header(2), [createdTransaction('t1', 'REWE')]))
    expect(screen.getByText(/Command · #2 · create_transaction · Desktop app/)).toBeTruthy()
    cleanup()
    localStorage.clear()
    await open('/history/entries/2', entryHandlers(header(2), [createdTransaction('t1', 'REWE')]))
    expect(document.body.textContent).not.toMatch(/#2|create_transaction/)
  })

  it('each block links to the history of its item', async () => {
    const { router } = await open(
      '/history/entries/2',
      entryHandlers(header(2), [createdTransaction('t1', 'REWE Markt')]),
    )
    const block = screen
      .getByRole('heading', { name: 'REWE Markt' })
      .closest('.change-block') as HTMLElement
    await userEvent.click(within(block).getByRole('link', { name: 'Show its history' }))
    await settle()
    expect(router.currentRoute.value.path).toBe('/history/transactions/t1')
  })

  it('a stale row whose entry was removed opens the not-found message', async () => {
    await open('/history/entries/77', entryHandlers(header(2), []))
    expect(screen.getByRole('heading', { level: 1 }).textContent).toBe('Not found')
    expect(screen.getByRole('link', { name: 'Go to Overview' })).toBeTruthy()
  })

  it('the creation entry opens like any other', async () => {
    await open('/history/entries/1', entryHandlers({ ...header(1), row: creation(1) }, []))
    expect(screen.getByRole('heading', { level: 1 }).textContent).toBe(
      "Created the book 'Household'",
    )
  })

  it("FEAT-IMPORT-GNUCASH-AC26: the import audit entry offers the import report with the result screen's content", async () => {
    const saved: { name: string; contents: string }[] = []
    const report = aReport({
      counts: { ...aReport().counts, accounts: 87, transactions: 12412, prices: 3210 },
      balances_checked: 87,
      imported_at: '2026-12-09T10:00:00Z',
    })
    const h = entryHandlers(
      header(
        2,
        { counts: [] },
        {
          kind: 'audit',
          command: 'import_gnucash',
          change_count: 0,
          has_details: true,
          summary: {
            key: 'history.import_gnucash',
            params: { accounts: '87', transactions: '12412', prices: '3210' },
          },
        },
      ),
      [],
      { history_entry_details: () => report },
    )
    await mountShell({
      path: '/history/entries/2',
      handlers: h,
      platform: {
        saveTextFile: (name, contents) => {
          saved.push({ name, contents })
          return Promise.resolve(true)
        },
      },
    })
    await settle()
    expect(screen.getByRole('heading', { level: 1 }).textContent).toBe(
      'Imported from GnuCash: 87 accounts, 12,412 transactions, 3,210 prices',
    )
    await userEvent.click(screen.getByRole('button', { name: 'Save import report…' }))
    await settle()
    expect(saved).toHaveLength(1)
    expect(saved[0]?.contents).toContain('All 87 account balances match GnuCash.')
    expect(saved[0]?.contents).toContain('12,412')
  })

  it('an entry without details offers no import report', async () => {
    await open(
      '/history/entries/4',
      entryHandlers(header(4), [], { history_entry_details: () => null }),
    )
    expect(screen.queryByRole('button', { name: 'Save import report…' })).toBeNull()
  })
})

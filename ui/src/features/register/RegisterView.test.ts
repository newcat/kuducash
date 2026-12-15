import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import type { RegisterEntryDto, SplitDto } from '@/api/generated/types'
import type { MockHandlers } from '@/api/mock'
import { localToday } from '@/api/queries'
import { PREFS_KEY } from '@/stores/prefs'
import { useRegisterFilters } from '@/stores/register-filters'
import { resetToasts, useToast } from '@/design-system/components/toast'
import { failWith, mountShell, settle, stubLayout } from '@/test/shell'
import {
  EUR,
  VWCE,
  entry,
  split,
  money,
  summary,
  handlers,
  list,
  open,
  grid,
  bodyRows,
  BOOK,
} from './testing'

const headers = () =>
  within(grid())
    .getAllByRole('columnheader')
    .map((h) => h.textContent.trim())
/** What a sighted user reads: the text without screen-reader-only parts. */
function visible(el: Element): string {
  const copy = el.cloneNode(true) as Element
  copy.querySelectorAll('.k-visually-hidden').forEach((e) => {
    e.remove()
  })
  return copy.textContent.replace(/[\u00a0\u202f]/g, ' ').trim()
}
const speech = (el: Element) =>
  [...el.querySelectorAll('.k-visually-hidden')].map((e) => e.textContent.trim()).join(' ')
function cell(row: Element, header: string): Element {
  const i = headers().indexOf(header)
  expect(i, header).toBeGreaterThanOrEqual(0)
  return row.querySelectorAll('[role="gridcell"]')[i] as Element
}
function summaryValue(label: string): string {
  const dt = screen.getByText(label, { selector: 'dt' })
  return visible(dt.nextElementSibling as Element)
}
function addDays(date: string, days: number): string {
  const d = new Date(`${date}T00:00:00Z`)
  d.setUTCDate(d.getUTCDate() + days)
  return d.toISOString().slice(0, 10)
}
function setPrefs(p: Record<string, unknown>) {
  localStorage.setItem(PREFS_KEY, JSON.stringify(p))
}

describe('RegisterView', () => {
  let restore: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    restore = stubLayout()
  })
  afterEach(() => {
    cleanup()
    restore()
  })

  it('the overflow menu lists Reconcile… first (FEAT-REGISTER 1.2)', async () => {
    await open('/accounts/checking', handlers(list([entry('t1')])))
    await userEvent.click(screen.getByRole('button', { name: 'More actions' }))
    const items = await screen.findAllByRole('menuitem')
    expect(items[0]?.textContent).toContain('Reconcile…')
  })

  it("FEAT-RECONCILE-AC13: a category's overflow menu has no Reconcile…", async () => {
    await open('/accounts/groceries', handlers(list([entry('t1', { account: 'groceries' })])))
    await userEvent.click(screen.getByRole('button', { name: 'More actions' }))
    const items = await screen.findAllByRole('menuitem')
    expect(items.some((i) => i.textContent.includes('Reconcile'))).toBe(false)
  })

  it("FEAT-RECONCILE-AC7: the register shows the badge 'Reconciliation in progress', and its Continue opens the reconcile view", async () => {
    const accounts = BOOK.map((a) =>
      a.id === 'checking'
        ? { ...a, pending_statement: { date: '2026-11-30', ending_balance: '1407.50' } }
        : a,
    )
    const { router } = await open(
      '/accounts/checking',
      handlers(list([entry('t1')]), summary(), {
        list_accounts: (r) => ({ total: accounts.length, offset: r.offset, rows: accounts }),
        reconcile_summary: () => {
          throw new Error('not in this test')
        },
      }),
    )
    const strip = screen.getByRole('region', { name: 'Summary' })
    expect(within(strip).getByText('Reconciliation in progress')).toBeTruthy()
    await userEvent.click(within(strip).getByRole('button', { name: 'Continue' }))
    await settle()
    expect(router.currentRoute.value.path).toBe('/accounts/checking/reconcile')
  })

  it('FEAT-REGISTER-AC41: the row shows the note below the description, not the memo', async () => {
    const splits = [
      { ...split('checking', '-42.50'), memo: 'card 4711' },
      split('groceries', '42.50'),
    ]
    const row = entry('t1', { desc: 'REWE Markt', amount: '-42.50', splits })
    row.transaction.notes = 'Weekly shop'
    await open('/accounts/checking', handlers(list([row])))
    const description = cell(bodyRows()[0] as Element, 'Description')
    expect(visible(description)).toBe('REWE MarktWeekly shop')
    expect(description.querySelector('.register__note')?.textContent).toBe('Weekly shop')
    expect(description.textContent).not.toContain('card 4711')
  })

  it('FEAT-REGISTER-AC41: a note of several lines shows its first line with "…", the full text in tooltip and accessible text', async () => {
    const row = entry('t1', { desc: 'REWE Markt' })
    row.transaction.notes = 'Line one\nLine two'
    await open('/accounts/checking', handlers(list([row])))
    const description = cell(bodyRows()[0] as Element, 'Description')
    const note = description.querySelector('.register__note') as HTMLElement
    expect(visible(note)).toBe('Line one…')
    expect(speech(description)).toContain('Line one\nLine two')
    await userEvent.hover(note.querySelector('[aria-hidden="true"]') as HTMLElement)
    const tooltip = await screen.findByRole('tooltip', {}, { timeout: 2000 })
    expect(tooltip.textContent).toContain('Line one\nLine two')
  })

  it('FEAT-REGISTER-AC41: a note starting with a blank line shows its first non-empty line', async () => {
    const row = entry('t1', { desc: 'REWE Markt' })
    row.transaction.notes = '\nsecond'
    await open('/accounts/checking', handlers(list([row])))
    const description = cell(bodyRows()[0] as Element, 'Description')
    expect(visible(description.querySelector('.register__note') as Element)).toBe('second')
  })

  it('no badge without a pending statement', async () => {
    await open('/accounts/checking', handlers(list([entry('t1')])))
    expect(screen.queryByText('Reconciliation in progress')).toBeNull()
  })

  it('FEAT-REGISTER-AC1: an empty account shows the empty state and a €0.00 balance', async () => {
    await open('/accounts/checking', handlers(list([])))
    expect(screen.getByRole('heading', { level: 1, name: 'Checking' })).toBeTruthy()
    expect(screen.getByText('No transactions yet.')).toBeTruthy()
    expect(summaryValue('Balance')).toBe('€0.00')
    expect(screen.queryByRole('grid')).toBeNull()
  })

  it('FEAT-REGISTER-AC4: the credit card balance shows −312,40 € in de-DE; a charge row reads "Charge, …"', async () => {
    setPrefs({ formats: 'de-DE' })
    const charge = entry('c1', { account: 'card', amount: '-20.00', balance: '-312.40' })
    await open('/accounts/card', handlers(list([charge]), summary({ balance: money('-312.40') })))
    expect(summaryValue('Balance')).toBe('−312,40 €')
    const amount = cell(bodyRows()[0] as Element, 'Amount (EUR)')
    expect(visible(amount)).toBe('−20,00')
    expect(speech(amount)).toMatch(/^Charge, 20 euros/)
    expect(visible(cell(bodyRows()[0] as Element, 'Balance'))).toBe('−312,40')
  })

  it('FEAT-REGISTER-AC5: a Groceries purchase shows +42.50 untinted with the tooltip Spent; a refund shows − with Refund', async () => {
    const purchase = entry('p', { account: 'groceries', other: 'checking', amount: '42.50' })
    const refund = entry('r', { account: 'groceries', other: 'checking', amount: '-10.00' })
    await open('/accounts/groceries', handlers(list([purchase, refund])))
    const [first, second] = bodyRows() as [HTMLElement, HTMLElement]
    const spent = cell(first, 'Amount (EUR)')
    expect(visible(spent)).toBe('+42.50')
    expect(spent.querySelector('.k-amount--positive')).toBeNull()
    expect(speech(spent)).toBe('Spent, 42 euros 50')
    expect(visible(cell(second, 'Amount (EUR)'))).toBe('−10.00')
    expect(speech(cell(second, 'Amount (EUR)'))).toMatch(/^Refund, 10 euros/)
    expect(headers()).not.toContain('Status')
    await userEvent.hover(spent.querySelector('[data-amount]') as Element)
    expect((await screen.findByRole('tooltip')).textContent).toContain('Spent')
  })

  it('money in is tinted in an asset register', async () => {
    await open('/accounts/checking', handlers(list([entry('in', { amount: '100.00' })])))
    const amount = cell(bodyRows()[0] as Element, 'Amount (EUR)')
    expect(amount.querySelector('.k-amount--positive')).not.toBeNull()
    expect(speech(amount)).toMatch(/^Money in, 100 euros/)
  })

  it('FEAT-REGISTER-AC11: next week is above the Upcoming divider, muted; summary shows Including upcoming', async () => {
    const today = localToday()
    const rows = [
      entry('next', { date: addDays(today, 7), desc: 'Rent' }),
      entry('now', { date: today, desc: 'Bakery' }),
      entry('before', { date: addDays(today, -1), desc: 'Pharmacy' }),
    ]
    await open(
      '/accounts/checking',
      handlers(
        list(rows),
        summary({ balance: money('-25.00'), including_upcoming: money('-37.50') }),
      ),
    )
    const [r0, r1, r2] = bodyRows() as [HTMLElement, HTMLElement, HTMLElement]
    expect(r0.textContent).toContain('Rent')
    expect(r0.classList.contains('k-table__row--muted')).toBe(true)
    expect(within(r1).getByRole('columnheader').textContent).toBe('Upcoming')
    expect(r2.textContent).toContain('Bakery')
    expect(r2.classList.contains('k-table__row--muted')).toBe(false)
    expect(summaryValue('Balance')).toBe('−€25.00')
    expect(summaryValue('Including upcoming')).toBe('−€37.50')
  })

  it('FEAT-REGISTER-AC12: a voided row has the badge, the struck original and "voided" speech', async () => {
    const voided = entry('v', {
      amount: '0.00',
      balance: '0.00',
      extra: {
        voided_amounts: money('-42.50'),
        transaction: {
          ...entry('v').transaction,
          void: { reason: 'Duplicate', voided_at: '2026-03-02T10:00:00Z', originals: [] },
        },
      },
    })
    await open('/accounts/checking', handlers(list([voided])))
    const row = bodyRows()[0] as Element
    expect(within(row as HTMLElement).getByText('Voided')).toBeTruthy()
    const amount = cell(row, 'Amount (EUR)')
    expect(amount.querySelector('s')?.textContent).toContain('−42.50')
    expect(speech(amount)).toContain('voided, was minus 42 euros 50')
  })

  it('FEAT-REGISTER-AC21: Include sub-accounts adds the Account column; placeholder toggle is on and disabled', async () => {
    const { client } = await open(
      '/accounts/checking',
      handlers(list([entry('a', { account: 'pocket', other: 'groceries' })])),
    )
    expect(headers()).not.toContain('Account')
    await userEvent.click(screen.getByRole('button', { name: 'More actions' }))
    await settle()
    const toggle = screen.getByRole('menuitemcheckbox', { name: 'Include sub-accounts' })
    expect(toggle.getAttribute('aria-checked')).toBe('false')
    await userEvent.click(toggle)
    await settle()
    expect(headers()).toContain('Account')
    expect(cell(bodyRows()[0] as Element, 'Account').textContent).toContain('Pocket money')
    const last = client.calls.filter((c) => c.name === 'register_page').at(-1)
    expect(last?.request).toMatchObject({ query: { scope: { include_subaccounts: true } } })
    expect(JSON.parse(localStorage.getItem(PREFS_KEY) ?? '{}')).toMatchObject({
      includeSubaccounts: { checking: true },
    })
    cleanup()

    await open(
      '/accounts/food',
      handlers(list([entry('g', { account: 'groceries', other: 'checking' })])),
    )
    expect(headers()).toContain('Account')
    await userEvent.click(screen.getByRole('button', { name: 'More actions' }))
    await settle()
    const locked = screen.getByRole('menuitemcheckbox', { name: 'Include sub-accounts' })
    expect(locked.getAttribute('aria-checked')).toBe('true')
    expect(locked.hasAttribute('data-disabled')).toBe(true)
  })

  it('FEAT-REGISTER-AC24: expert mode shows Debit and Credit with unsigned amounts and a raw balance', async () => {
    setPrefs({ expert: true })
    const rows = [
      entry('in', { amount: '100.00', balance: '57.50' }),
      entry('out', { amount: '-42.50', balance: '-42.50' }),
    ]
    const { client } = await open('/accounts/checking', handlers(list(rows)))
    expect(headers()).toEqual([
      'Date',
      'Description',
      'Transfer',
      'R',
      'Debit',
      'Credit',
      'Balance',
    ])
    const [r0, r1] = bodyRows() as [HTMLElement, HTMLElement]
    expect(visible(cell(r0, 'Debit'))).toBe('100.00')
    expect(visible(cell(r0, 'Credit'))).toBe('')
    expect(visible(cell(r1, 'Credit'))).toBe('42.50')
    expect(visible(cell(r1, 'Balance'))).toBe('−42.50')
    expect(cell(r0, 'Transfer').textContent).toContain('Food › Groceries')
    const call = client.calls.find((c) => c.name === 'register_page')
    expect(call?.request).toMatchObject({ query: { sign: 'expert' } })
  })

  it('FEAT-REGISTER-AC25: a VWCE row shows Shares +5.0000, Price 200 EUR, Value 1,000.00 and Shares held', async () => {
    const buy = entry('buy', {
      account: 'broker',
      other: 'checking',
      amount: '5.0000',
      balance: '5.0000',
      commodity: VWCE,
      extra: { security: { value: '1000.00', price: '200' } },
    })
    await open(
      '/accounts/broker',
      handlers(list([buy]), summary({ balance: money('5.0000', VWCE) })),
    )
    const row = bodyRows()[0] as Element
    expect(visible(cell(row, 'Shares'))).toBe('+5.0000')
    expect(visible(cell(row, 'Price'))).toBe('200 EUR')
    expect(visible(cell(row, 'Value (EUR)'))).toBe('1,000.00')
    expect(visible(cell(row, 'Shares held'))).toBe('5.0000')
  })

  it('mixed currencies hide the Balance column and show the note', async () => {
    const rows = [
      entry('e', { account: 'groceries', other: 'checking', amount: '10.00', balance: null }),
      entry('u', {
        account: 'groceries',
        other: 'checking',
        amount: '5.00',
        balance: null,
        commodity: 'c-usd',
      }),
    ]
    await open(
      '/accounts/food',
      handlers(
        list(rows),
        summary({
          mixed: true,
          balance: [
            { amount: '10.00', commodity: EUR },
            { amount: '5.00', commodity: 'c-usd' },
          ],
        }),
      ),
    )
    expect(headers()).not.toContain('Balance')
    expect(headers()).toContain('Amount')
    expect(
      screen.getByText("Balances aren't shown because these accounts use different currencies."),
    ).toBeTruthy()
    expect(visible(cell(bodyRows()[0] as Element, 'Amount'))).toBe('+€10.00')
  })

  it('the Number column appears only when has_numbers', async () => {
    const numbered = entry('n', { extra: {} })
    numbered.transaction.number = '1042'
    await open('/accounts/checking', handlers(list([numbered]), summary({ has_numbers: true })))
    expect(headers()).toContain('Number')
    expect(cell(bodyRows()[0] as Element, 'Number').textContent).toContain('1042')
    cleanup()
    await open('/accounts/checking', handlers(list([entry('x')])))
    expect(headers()).not.toContain('Number')
  })

  it('opening /accounts/a/transactions/t selects and scrolls to t; an unknown id falls back to /accounts/a', async () => {
    const rows = [entry('t1'), entry('t2'), entry('t3')]
    const { router, client } = await open(
      '/accounts/checking/transactions/t2',
      handlers(list(rows)),
    )
    expect(client.calls.some((c) => c.name === 'register_position_of')).toBe(true)
    expect(bodyRows()[1]?.getAttribute('aria-selected')).toBe('true')
    await userEvent.click(
      within(bodyRows()[2] as HTMLElement).getAllByRole('gridcell')[1] as Element,
    )
    await settle()
    expect(router.currentRoute.value.fullPath).toBe('/accounts/checking/transactions/t3')
    cleanup()
    const second = await open('/accounts/checking/transactions/nope', handlers(list(rows)))
    expect(second.router.currentRoute.value.fullPath).toBe('/accounts/checking')
  })

  it('a failed page shows Retry and keeps loaded rows', async () => {
    const all = Array.from({ length: 1000 }, (_, i) => entry(`t${String(i)}`))
    await open(
      '/accounts/checking',
      handlers(list(all), summary(), {
        register_page: (r) => {
          if (r.offset >= 200) failWith('storage.io')()
          return {
            total: 1000,
            matched: 1000,
            offset: r.offset,
            rows: all.slice(r.offset, r.offset + r.limit),
          }
        },
      }),
    )
    expect(screen.getByRole('button', { name: 'Try again' })).toBeTruthy()
    expect(bodyRows().length).toBeGreaterThan(0)
    expect(bodyRows()[0]?.textContent).toContain('Row t0')
  })

  describe('filters and Go to date', () => {
    const forty = Array.from({ length: 40 }, (_, i) =>
      entry(`t${String(i)}`, {
        desc: i % 13 === 0 ? 'REWE Markt' : `Shop ${String(i)}`,
        balance: `${String(-i)}.00`,
      }),
    )
    /** The core filters; this stand-in matches description text only. */
    function filtered(): MockHandlers {
      return handlers(list(forty), summary(), {
        register_page: (r) => {
          const terms = r.query.filter?.terms ?? []
          const rows = forty.filter((e) =>
            terms.every((t) =>
              e.transaction.description.toLowerCase().includes(t.text.toLowerCase()),
            ),
          )
          return {
            total: 40,
            matched: rows.length,
            offset: r.offset,
            rows: rows.slice(r.offset, r.offset + r.limit),
          }
        },
      })
    }
    const lastQuery = (client: { calls: { name: string; request: unknown }[] }) =>
      (
        client.calls.filter((c) => c.name === 'register_page').at(-1)?.request as {
          query: { filter: Record<string, unknown> | null }
        }
      ).query

    it('FEAT-REGISTER-AC22: This month + "rewe" sends from/to/terms and shows "Showing 4 of 40 transactions"; balances equal the unfiltered ones', async () => {
      const { client } = await open('/accounts/checking', filtered())
      const unfiltered = new Map(
        bodyRows().map((r) => [r.textContent, visible(cell(r, 'Balance'))] as const),
      )
      await userEvent.click(screen.getByRole('combobox', { name: 'Period' }))
      await settle()
      await userEvent.click(screen.getByRole('option', { name: 'This month' }))
      await userEvent.type(screen.getByRole('searchbox', { name: 'Search' }), 'rewe')
      await settle()
      const today = localToday()
      const filter = lastQuery(client).filter
      expect(filter).toMatchObject({
        terms: [{ kind: 'word', text: 'rewe', amount: null }],
        from: `${today.slice(0, 7)}-01`,
      })
      expect(String(filter?.to)).toMatch(new RegExp(`^${today.slice(0, 7)}-(28|29|30|31)$`))
      expect(screen.getByText('Showing 4 of 40 transactions')).toBeTruthy()
      const rows = bodyRows()
      expect(rows).toHaveLength(4)
      for (const r of rows) {
        expect(r.textContent).toContain('REWE Markt')
        const before = [...unfiltered.entries()].find(([k]) => k === r.textContent)
        if (before) expect(visible(cell(r, 'Balance'))).toBe(before[1])
      }
      expect(visible(cell(rows[1] as Element, 'Balance'))).toBe('−13.00')
    })

    it('FEAT-SEARCH-AC19: the filter sends terms; "42,50" in de-DE is a word with amount 42.50', async () => {
      setPrefs({ formats: 'de-DE' })
      const { client } = await open('/accounts/checking', filtered())
      await userEvent.type(screen.getByRole('searchbox', { name: 'Search' }), '42,50')
      await settle()
      expect(lastQuery(client).filter).toMatchObject({
        terms: [{ kind: 'word', text: '42,50', amount: '42.50' }],
      })
    })

    it('FEAT-SEARCH-AC19: the filter sends words, phrases and amounts as terms', async () => {
      const { client } = await open('/accounts/checking', filtered())
      await userEvent.type(
        screen.getByRole('searchbox', { name: 'Search' }),
        'rewe 42.50 "rewe markt',
      )
      await settle()
      expect(lastQuery(client).filter).toMatchObject({
        terms: [
          { kind: 'word', text: 'rewe', amount: null },
          { kind: 'word', text: '42.50', amount: '42.50' },
          { kind: 'phrase', text: 'rewe markt', amount: null },
        ],
      })
    })

    it('Clear filters resets the store and the query', async () => {
      const { client } = await open('/accounts/checking', filtered())
      useRegisterFilters().set('checking', {
        ...useRegisterFilters().get('checking'),
        text: 'rewe',
      })
      await settle()
      expect(screen.getByText('Showing 4 of 40 transactions')).toBeTruthy()
      await userEvent.click(screen.getByRole('button', { name: 'Clear filters' }))
      await settle()
      expect(useRegisterFilters().get('checking').text).toBe('')
      expect(lastQuery(client).filter).toBeNull()
      expect(screen.queryByText(/^Showing/)).toBeNull()
      expect(screen.getByRole<HTMLInputElement>('searchbox', { name: 'Search' }).value).toBe('')
    })

    it('filters are kept per account for the session', async () => {
      const { router, client } = await open('/accounts/checking', filtered())
      useRegisterFilters().set('checking', {
        ...useRegisterFilters().get('checking'),
        text: 'rewe',
      })
      await settle()
      await router.push('/accounts/savings')
      await settle()
      expect(lastQuery(client).filter).toBeNull()
      await router.push('/accounts/checking')
      await settle()
      expect(lastQuery(client).filter).toMatchObject({
        terms: [{ kind: 'word', text: 'rewe', amount: null }],
      })
      expect(screen.getByRole<HTMLInputElement>('searchbox', { name: 'Search' }).value).toBe('rewe')
    })

    it('no results shows "No transactions match these filters." with Clear filters', async () => {
      await open('/accounts/checking', filtered())
      useRegisterFilters().set('checking', {
        ...useRegisterFilters().get('checking'),
        text: 'nothing like it',
      })
      await settle()
      expect(screen.getByText('No transactions match these filters.')).toBeTruthy()
      expect(screen.queryByRole('grid')).toBeNull()
      await userEvent.click(
        screen.getAllByRole('button', { name: 'Clear filters' }).at(-1) as HTMLElement,
      )
      expect(await screen.findByRole('grid')).toBeTruthy()
    })

    it('Go to date selects the row the core returns and scrolls to it', async () => {
      const dated = Array.from({ length: 30 }, (_, i) =>
        entry(`d${String(i)}`, { date: addDays('2026-03-30', -i) }),
      )
      const { router, client } = await open('/accounts/checking', handlers(list(dated)))
      await userEvent.click(screen.getByRole('button', { name: 'More actions' }))
      await settle()
      await userEvent.click(screen.getByRole('menuitem', { name: 'Go to date…' }))
      await settle()
      const dialog = screen.getByRole('dialog', { name: 'Go to date' })
      const paste = new Event('paste', { bubbles: true, cancelable: true }) as Event & {
        clipboardData: { getData: () => string }
      }
      paste.clipboardData = { getData: () => '2026-03-10' }
      ;(dialog.querySelector('[data-reka-date-field-segment="day"]') as Element).dispatchEvent(
        paste,
      )
      await settle()
      await userEvent.click(within(dialog).getByRole('button', { name: 'Go' }))
      await settle()
      const call = client.calls.filter((c) => c.name === 'register_go_to_date').at(-1)
      expect(call?.request).toMatchObject({ date: '2026-03-10' })
      expect(router.currentRoute.value.fullPath).toBe('/accounts/checking/transactions/d20')
      expect(screen.queryByRole('dialog', { name: 'Go to date' })).toBeNull()
      // The table scrolled to the row and made it active (stubLayout can't scroll for real).
      expect(grid().getAttribute('aria-activedescendant')).toMatch(/-r20-c0$/)
    })
  })

  describe('row commands', () => {
    /** A book that changes: delete, void, set_cleared and undo act on `rows`. */
    function stateful(initial: RegisterEntryDto[], over: MockHandlers = {}) {
      let rows = [...initial]
      const undos: (() => void)[] = []
      const committed = { seq: 2 }
      const replace = (id: string, f: (e: RegisterEntryDto) => RegisterEntryDto) => {
        const before = rows
        rows = rows.map((e) => (e.transaction.id === id ? f(e) : e))
        undos.push(() => {
          rows = before
        })
        return rows.find((e) => e.transaction.id === id) as RegisterEntryDto
      }
      const h = handlers(
        (offset, limit) => ({ total: rows.length, rows: rows.slice(offset, offset + limit) }),
        summary(),
        {
          register_summary: () =>
            summary({
              cleared: money(rows.some((e) => e.status === 'cleared') ? '-12.50' : '0.00'),
            }),
          register_position_of: (r) => {
            const i = rows.findIndex((e) => e.transaction.id === r.transaction)
            return i < 0 ? null : i
          },
          delete_transaction: (r) => {
            const before = rows
            rows = rows.filter((e) => e.transaction.id !== r.id)
            undos.push(() => {
              rows = before
            })
            return { value: null, ...committed }
          },
          void_transaction: (r) => ({
            value: replace(r.id, (e) => ({
              ...e,
              amounts: money('0.00'),
              voided_amounts: e.amounts,
              transaction: {
                ...e.transaction,
                void: { reason: r.reason, voided_at: '2026-03-02T10:00:00Z', originals: [] },
              },
            })).transaction,
            ...committed,
          }),
          set_cleared: (r) => ({
            value: r.transactions.map(
              (id) =>
                replace(id, (e) => ({ ...e, status: r.cleared ? 'cleared' : 'not_reconciled' }))
                  .transaction,
            ),
            ...committed,
          }),
          undo: () => {
            undos.pop()?.()
            return { value: { key: 'history.undo', params: {} }, ...committed }
          },
          peek_undo: () => null,
          peek_redo: () => null,
          ...over,
        },
      )
      return { h, rows: () => rows }
    }
    const rewe = () => entry('t1', { desc: 'REWE Markt' })
    const lastToast = () => useToast().toasts.value.at(-1)
    async function focusGrid() {
      grid().focus()
      await settle()
    }

    afterEach(() => {
      resetToasts()
    })

    it('FEAT-REGISTER-AC13: Delete removes the row without a dialog and shows the toast; Undo restores it', async () => {
      const book = stateful([rewe(), entry('t2')])
      const { client } = await open('/accounts/checking/transactions/t1', book.h)
      await focusGrid()
      await userEvent.keyboard('{Delete}')
      await settle()
      expect(screen.queryByRole('dialog')).toBeNull()
      expect(client.calls.find((c) => c.name === 'delete_transaction')?.request).toEqual({
        id: 't1',
      })
      expect(
        bodyRows()
          .map((r) => r.textContent)
          .join(),
      ).not.toContain('REWE Markt')
      expect(lastToast()?.text).toBe("Deleted transaction 'REWE Markt'")
      await lastToast()?.action?.run()
      await settle()
      expect(client.calls.some((c) => c.name === 'undo')).toBe(true)
      expect(bodyRows()[0]?.textContent).toContain('REWE Markt')
    })

    it('delete then Undo selects the restored row', async () => {
      const book = stateful([rewe(), entry('t2')])
      const { router } = await open('/accounts/checking/transactions/t1', book.h)
      await focusGrid()
      await userEvent.keyboard('{Delete}')
      await settle()
      // No "not found" redirect while the URL points at the deleted row.
      expect(router.currentRoute.value.fullPath).toBe('/accounts/checking/transactions/t1')
      await lastToast()?.action?.run()
      await settle()
      expect(router.currentRoute.value.fullPath).toBe('/accounts/checking/transactions/t1')
      expect(bodyRows()[0]?.getAttribute('aria-selected')).toBe('true')
    })

    it('right-clicking a row that is not selected opens the menu for that row', async () => {
      const book = stateful([rewe(), entry('t2', { desc: 'Bakery' })])
      const { client, router } = await open('/accounts/checking/transactions/t1', book.h)
      const bakery = bodyRows().find((r) => r.textContent.includes('Bakery')) as HTMLElement
      const cell = within(bakery).getAllByRole('gridcell')[1] as HTMLElement
      cell.dispatchEvent(
        new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: 5, clientY: 5 }),
      )
      await settle()
      expect(router.currentRoute.value.fullPath).toBe('/accounts/checking/transactions/t2')
      await userEvent.click(screen.getByRole('menuitem', { name: /^Delete transaction/ }))
      await settle()
      expect(client.calls.find((c) => c.name === 'delete_transaction')?.request).toEqual({
        id: 't2',
      })
    })

    it('reversing the order keeps the table and finds the selected row again', async () => {
      const book = stateful([rewe(), entry('t2', { desc: 'Bakery' })])
      const { client } = await open('/accounts/checking/transactions/t2', book.h)
      const before = grid()
      await userEvent.click(screen.getByRole('button', { name: 'More actions' }))
      await settle()
      await userEvent.click(screen.getByRole('menuitem', { name: 'Show oldest first' }))
      await settle()
      // The rows stay while the new order loads: no skeleton, no remounted table.
      expect(grid()).toBe(before)
      const located = client.calls.filter((c) => c.name === 'register_position_of')
      expect(located.at(-1)?.request).toMatchObject({
        query: { order: 'oldest_first' },
        transaction: 't2',
      })
    })

    it('FEAT-REGISTER-AC14: Void… requires a reason; "cheque cancelled" is sent; toast with Undo', async () => {
      const book = stateful([rewe()])
      const { client } = await open('/accounts/checking/transactions/t1', book.h)
      await userEvent.click(screen.getByRole('button', { name: 'More actions' }))
      await settle()
      await userEvent.click(screen.getByRole('menuitem', { name: 'Void transaction…' }))
      await settle()
      const dialog = screen.getByRole('dialog', { name: 'Void transaction' })
      const confirm = within(dialog).getByRole('button', { name: 'Void' })
      expect(confirm.hasAttribute('disabled')).toBe(true)
      const reason = within(dialog).getByRole('textbox', {
        name: 'Why are you voiding this transaction?',
      })
      await userEvent.type(reason, '   ')
      expect(confirm.hasAttribute('disabled')).toBe(true)
      await userEvent.clear(reason)
      await userEvent.type(reason, 'cheque cancelled')
      await userEvent.click(confirm)
      await settle()
      expect(client.calls.find((c) => c.name === 'void_transaction')?.request).toEqual({
        id: 't1',
        reason: 'cheque cancelled',
      })
      expect(lastToast()?.text).toBe("Voided transaction 'REWE Markt'")
      expect(lastToast()?.action).toBeTruthy()
      expect(within(bodyRows()[0] as HTMLElement).getByText('Voided')).toBeTruthy()
    })

    it('FEAT-REGISTER-AC15: C marks the row cleared, updates the Cleared summary, C again reverts', async () => {
      const book = stateful([rewe()])
      const { client } = await open('/accounts/checking/transactions/t1', book.h)
      expect(summaryValue('Cleared')).toBe('€0.00')
      await focusGrid()
      await userEvent.keyboard('c')
      await settle()
      expect(client.calls.filter((c) => c.name === 'set_cleared').at(-1)?.request).toEqual({
        account: 'checking',
        transactions: ['t1'],
        cleared: true,
      })
      expect(
        within(cell(bodyRows()[0] as Element, 'Status') as HTMLElement).getByLabelText('Cleared'),
      ).toBeTruthy()
      expect(summaryValue('Cleared')).toBe('−€12.50')
      expect(lastToast()).toBeUndefined()
      await focusGrid()
      await userEvent.keyboard('c')
      await settle()
      expect(client.calls.filter((c) => c.name === 'set_cleared').at(-1)?.request).toMatchObject({
        cleared: false,
      })
      expect(summaryValue('Cleared')).toBe('€0.00')
    })

    it('clicking the status cell toggles cleared; a failure rolls back with the inline error', async () => {
      const book = stateful([rewe()], {
        set_cleared: failWith('transaction.reconciled_not_toggled'),
      })
      await open('/accounts/checking/transactions/t1', book.h)
      const status = cell(bodyRows()[0] as Element, 'Status')
      await userEvent.click(status.querySelector('.register__status') as Element)
      await settle()
      expect(
        screen.getByText(/Reconciled transactions are changed during reconciliation\./),
      ).toBeTruthy()
      expect(status.querySelector('[aria-label="Cleared"]')).toBeNull()
    })

    it('FEAT-REGISTER-AC15: C on a reconciled row does nothing and shows the explanation', async () => {
      const locked = entry('t1', { desc: 'REWE Markt', extra: { status: 'reconciled' } })
      const book = stateful([locked])
      const { client } = await open('/accounts/checking/transactions/t1', book.h)
      await focusGrid()
      await userEvent.keyboard('c')
      await settle()
      expect(client.calls.some((c) => c.name === 'set_cleared')).toBe(false)
      expect(lastToast()?.text).toBe('Reconciled transactions are changed during reconciliation.')
    })

    it('FEAT-REGISTER-AC19: J opens Groceries with the transaction selected; Back returns to Checking with the same selection', async () => {
      const book = stateful([entry('t0'), rewe()])
      const { router } = await open('/accounts/checking/transactions/t1', book.h)
      await focusGrid()
      await userEvent.keyboard('j')
      await settle()
      expect(router.currentRoute.value.fullPath).toBe('/accounts/groceries/transactions/t1')
      expect(screen.getByRole('heading', { level: 1, name: 'Groceries' })).toBeTruthy()
      expect(bodyRows()[1]?.getAttribute('aria-selected')).toBe('true')
      router.back()
      await settle()
      expect(router.currentRoute.value.fullPath).toBe('/accounts/checking/transactions/t1')
      expect(bodyRows()[1]?.getAttribute('aria-selected')).toBe('true')
    })

    it('J on a split transaction opens a menu of the other accounts', async () => {
      const splitRow = entry('t1', {
        splits: [
          {
            ...entry('x').transaction.splits[0],
            account: 'checking',
            amount: '-20.00',
          } as SplitDto,
          { ...entry('x').transaction.splits[1], id: 'a', account: 'groceries' } as SplitDto,
          { ...entry('x').transaction.splits[1], id: 'b', account: 'salary' } as SplitDto,
        ],
      })
      const { router } = await open('/accounts/checking/transactions/t1', stateful([splitRow]).h)
      await focusGrid()
      await userEvent.keyboard('j')
      await settle()
      const menu = screen.getByRole('menu')
      expect(
        within(menu)
          .getAllByRole('menuitem')
          .map((m) => m.textContent.trim()),
      ).toEqual(['Food › Groceries', 'Salary'])
      await userEvent.click(within(menu).getByRole('menuitem', { name: 'Salary' }))
      await settle()
      expect(router.currentRoute.value.fullPath).toBe('/accounts/salary/transactions/t1')
    })

    it('F focuses the text filter; FEAT-REGISTER-AC28: typing C, J or F there enters the characters and runs no command', async () => {
      const book = stateful([rewe()])
      const { client, router } = await open('/accounts/checking/transactions/t1', book.h)
      await focusGrid()
      await userEvent.keyboard('f')
      await settle()
      const search = screen.getByRole<HTMLInputElement>('searchbox', { name: 'Search' })
      expect(document.activeElement).toBe(search)
      await userEvent.keyboard('cjf')
      expect(search.value).toBe('cjf')
      expect(client.calls.some((c) => c.name === 'set_cleared')).toBe(false)
      expect(router.currentRoute.value.fullPath).toBe('/accounts/checking/transactions/t1')
    })

    it('Mod+Backspace deletes on macOS and Delete elsewhere', async () => {
      const book = stateful([rewe(), entry('t2')])
      const mac = await mountShell({
        path: '/accounts/checking/transactions/t1',
        handlers: book.h,
        platform: { isMac: true },
      })
      await settle()
      await focusGrid()
      await userEvent.keyboard('{Delete}')
      await settle()
      expect(mac.client.calls.some((c) => c.name === 'delete_transaction')).toBe(false)
      await userEvent.keyboard('{Meta>}{Backspace}{/Meta}')
      await settle()
      expect(mac.client.calls.some((c) => c.name === 'delete_transaction')).toBe(true)
    })
  })
})

import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import type {
  AccountDto,
  CommodityDto,
  RegisterEntryDto,
  RegisterSummaryDto,
  SplitDto,
} from '@/api/generated/types'
import type { MockHandlers } from '@/api/mock'
import { localToday } from '@/api/queries'
import { PREFS_KEY } from '@/stores/prefs'
import { useRegisterFilters } from '@/stores/register-filters'
import { ACCOUNTS, failWith, mountShell, openBookHandlers, settle, stubLayout } from '@/test/shell'

const EUR = 'c-eur'
const VWCE = 'c-vwce'

function split(account: string, amount: string): SplitDto {
  return {
    id: `s-${account}-${amount}`,
    account,
    value: amount,
    amount,
    memo: '',
    action: null,
    reconcile: { kind: 'not_reconciled' },
  }
}

const neg = (a: string) => (a.startsWith('-') ? a.slice(1) : `-${a}`)

function entry(
  id: string,
  o: {
    account?: string
    other?: string
    date?: string
    desc?: string
    amount?: string
    balance?: string | null
    commodity?: string
    extra?: Partial<RegisterEntryDto>
    splits?: SplitDto[]
  } = {},
): RegisterEntryDto {
  const amount = o.amount ?? '-12.50'
  const account = o.account ?? 'checking'
  return {
    transaction: {
      id,
      currency: EUR,
      post_date: o.date ?? '2026-03-01',
      entered_at: '2026-03-01T10:00:00Z',
      number: null,
      description: o.desc ?? `Row ${id}`,
      notes: null,
      splits: o.splits ?? [split(account, amount), split(o.other ?? 'groceries', neg(amount))],
      void: null,
    },
    amounts: [{ amount, commodity: o.commodity ?? EUR }],
    balance: o.balance === undefined ? amount : o.balance,
    status: 'not_reconciled',
    voided_amounts: [],
    security: null,
    ...o.extra,
  }
}

const money = (amount: string, commodity = EUR) => [{ amount, commodity }]

function summary(over: Partial<RegisterSummaryDto> = {}): RegisterSummaryDto {
  return {
    balance: money('0.00'),
    cleared: money('0.00'),
    including_upcoming: null,
    has_numbers: false,
    mixed: false,
    ...over,
  }
}

const VWCE_COMMODITY: CommodityDto = {
  id: VWCE,
  namespace: 'FUND',
  symbol: 'VWCE',
  name: 'Vanguard FTSE All-World',
  scale: 4,
  is_currency: false,
}
const EUR_COMMODITY: CommodityDto = {
  id: EUR,
  namespace: 'CURRENCY',
  symbol: 'EUR',
  name: 'Euro',
  scale: 2,
  is_currency: true,
}
const checking = ACCOUNTS.find((a) => a.id === 'checking') as AccountDto
const BOOK: AccountDto[] = [
  ...ACCOUNTS,
  { ...checking, id: 'pocket', name: 'Pocket money', parent: 'checking' },
  { ...checking, id: 'broker', name: 'World fund', kind: 'investment', commodity: VWCE },
]

function handlers(
  rows: (offset: number, limit: number) => { total: number; rows: RegisterEntryDto[] },
  sum: RegisterSummaryDto = summary(),
  over: MockHandlers = {},
): MockHandlers {
  return openBookHandlers({
    list_accounts: (r) => ({ total: BOOK.length, offset: r.offset, rows: BOOK }),
    list_commodities: () => ({ total: 2, offset: 0, rows: [EUR_COMMODITY, VWCE_COMMODITY] }),
    register_page: (r) => {
      const page = rows(r.offset, r.limit)
      return { total: page.total, matched: page.total, offset: r.offset, rows: page.rows }
    },
    register_summary: () => sum,
    register_position_of: (r) => {
      const all = rows(0, 500).rows
      const i = all.findIndex((e) => e.transaction.id === r.transaction)
      return i < 0 ? null : i
    },
    register_go_to_date: (r) => {
      const all = rows(0, 500).rows
      const i = all.findIndex((e) => e.transaction.post_date <= r.date)
      return i < 0 ? Math.max(all.length - 1, 0) : i
    },
    ...over,
  })
}

const list = (all: RegisterEntryDto[]) => (offset: number, limit: number) => ({
  total: all.length,
  rows: all.slice(offset, offset + limit),
})

async function open(path: string, h: MockHandlers) {
  const mounted = await mountShell({ path, handlers: h })
  await settle()
  return mounted
}

const grid = () => screen.getByRole('grid')
const bodyRows = () => within(grid()).getAllByRole('row').slice(1)
const headers = () =>
  within(grid())
    .getAllByRole('columnheader')
    .map((h) => h.textContent.trim())
/** What a sighted user reads: the text without screen-reader-only parts. */
function visible(el: Element): string {
  const copy = el.cloneNode(true) as Element
  copy.querySelectorAll('.o-visually-hidden').forEach((e) => {
    e.remove()
  })
  return copy.textContent.replace(/[\u00a0\u202f]/g, ' ').trim()
}
const speech = (el: Element) =>
  [...el.querySelectorAll('.o-visually-hidden')].map((e) => e.textContent.trim()).join(' ')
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
    expect(spent.querySelector('.o-amount--positive')).toBeNull()
    expect(speech(spent)).toBe('Spent, 42 euros 50')
    expect(visible(cell(second, 'Amount (EUR)'))).toBe('−10.00')
    expect(speech(cell(second, 'Amount (EUR)'))).toMatch(/^Refund, 10 euros/)
    expect(headers()).not.toContain('Status')
    await userEvent.hover(spent.querySelector('[data-amount]') as Element)
    await new Promise((r) => setTimeout(r, 650))
    expect((await screen.findByRole('tooltip')).textContent).toContain('Spent')
  })

  it('money in is tinted in an asset register', async () => {
    await open('/accounts/checking', handlers(list([entry('in', { amount: '100.00' })])))
    const amount = cell(bodyRows()[0] as Element, 'Amount (EUR)')
    expect(amount.querySelector('.o-amount--positive')).not.toBeNull()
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
    expect(r0.classList.contains('o-table__row--muted')).toBe(true)
    expect(within(r1).getByRole('columnheader').textContent).toBe('Upcoming')
    expect(r2.textContent).toContain('Bakery')
    expect(r2.classList.contains('o-table__row--muted')).toBe(false)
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
          const text = r.query.filter?.text?.toLowerCase() ?? null
          const rows =
            text === null
              ? forty
              : forty.filter((e) => e.transaction.description.toLowerCase().includes(text))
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

    it('FEAT-REGISTER-AC22: This month + "rewe" sends from/to/text and shows "Showing 4 of 40 transactions"; balances equal the unfiltered ones', async () => {
      const { client } = await open('/accounts/checking', filtered())
      const unfiltered = new Map(
        bodyRows().map((r) => [r.textContent, visible(cell(r, 'Balance'))] as const),
      )
      await userEvent.click(screen.getByRole('combobox', { name: 'Period' }))
      await settle()
      await userEvent.click(screen.getByRole('option', { name: 'This month' }))
      await userEvent.type(screen.getByRole('searchbox', { name: 'Search' }), 'rewe')
      await new Promise((r) => setTimeout(r, 250))
      await settle()
      const today = localToday()
      const filter = lastQuery(client).filter
      expect(filter).toMatchObject({ text: 'rewe', from: `${today.slice(0, 7)}-01`, amount: null })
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

    it('typing an amount in de-DE ("42,50") also sends amount 42.50', async () => {
      setPrefs({ formats: 'de-DE' })
      const { client } = await open('/accounts/checking', filtered())
      await userEvent.type(screen.getByRole('searchbox', { name: 'Search' }), '42,50')
      await new Promise((r) => setTimeout(r, 250))
      await settle()
      expect(lastQuery(client).filter).toMatchObject({ text: '42,50', amount: '42.50' })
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
      expect(lastQuery(client).filter).toMatchObject({ text: 'rewe' })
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
      await settle()
      expect(screen.getByRole('grid')).toBeTruthy()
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
})

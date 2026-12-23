import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import type { AccountDto, SidebarBalancesDto, SidebarValueDto } from '@/api/generated/types'
import { usePrefsStore } from '@/stores/prefs'
import { mountShell, openBookHandlers, settle, stubLayout } from '@/test/shell'

const EUR = 'c-eur'
const USD = 'c-usd'
const VWCE = 'c-vwce'

function acct(id: string, name: string, extra: Partial<AccountDto>): AccountDto {
  return {
    id,
    name,
    class: 'asset',
    kind: 'bank',
    commodity: EUR,
    parent: null,
    placeholder: false,
    hidden: false,
    code: null,
    description: null,
    notes: null,
    last_statement: null,
    pending_statement: null,
    statement_ref: null,
    csv_layout_saved: false,
    forget_csv_layout: false,
    ...extra,
  }
}

const ACCOUNTS = [
  acct('checking', 'Checking', {}),
  acct('us', 'Savings US', { commodity: USD }),
  acct('card', 'Credit card', { class: 'liability', kind: 'credit_card' }),
  acct('vwce', 'World fund', { kind: 'investment', commodity: VWCE }),
  acct('groceries', 'Groceries', { class: 'expense', kind: 'category' }),
]

const COMMODITIES = [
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
  {
    id: USD,
    namespace: 'CURRENCY',
    symbol: 'USD',
    name: 'Dollar',
    scale: 2,
    is_currency: true,
    isin: null,
    price_provider: null,
    provider_params: [],
  },
  {
    id: VWCE,
    namespace: 'XETRA',
    symbol: 'VWCE',
    name: 'Vanguard',
    scale: 4,
    is_currency: false,
    isin: null,
    price_provider: null,
    provider_params: [],
  },
]

const m = (amount: string, commodity = EUR) => ({ amount, commodity })

function balances(over: { vwce?: SidebarValueDto; incomplete?: boolean } = {}): SidebarBalancesDto {
  const rows: { account: string; value: SidebarValueDto }[] = [
    { account: 'checking', value: { kind: 'balance', money: m('3180.25') } },
    { account: 'us', value: { kind: 'balance', money: m('1000.00', USD) } },
    { account: 'card', value: { kind: 'balance', money: m('-312.40') } },
    {
      account: 'vwce',
      value: over.vwce ?? {
        kind: 'valued',
        valuation: { status: 'converted', amount: m('1000.00'), prices_used: [] },
        holding: {
          quantity: m('5.0000', VWCE),
          unit_price: m('200', EUR),
          price_date: '2026-11-28',
        },
      },
    },
    { account: 'groceries', value: { kind: 'balance', money: m('412.80') } },
  ]
  return {
    total: rows.length,
    offset: 0,
    rows,
    net_worth: over.incomplete
      ? {
          status: 'missing',
          known: m('2867.85'),
          unconverted: [m('1000.00', USD)],
          prices_used: [],
        }
      : { status: 'converted', known: m('3787.85'), unconverted: [], prices_used: [] },
  }
}

async function open(b: SidebarBalancesDto = balances()) {
  const periods: string[] = []
  const mounted = await mountShell({
    path: '/overview',
    handlers: openBookHandlers({
      list_accounts: (r) => ({ total: ACCOUNTS.length, offset: r.offset, rows: ACCOUNTS }),
      list_commodities: () => ({ total: 3, offset: 0, rows: COMMODITIES }),
      sidebar_balances: (r) => {
        periods.push(r.period)
        // The core sends not_shown for categories when totals are off.
        if (r.period !== 'none') return b
        return {
          ...b,
          rows: b.rows.map((x) =>
            x.account === 'groceries' ? { ...x, value: { kind: 'not_shown' as const } } : x,
          ),
        }
      },
    }),
  })
  return { ...mounted, periods }
}

const row = (name: RegExp) => within(screen.getByRole('tree')).getByRole('treeitem', { name })
/** Intl puts (narrow) no-break spaces in amounts and dates. */
const norm = (s: string | null | undefined) => (s ?? '').replace(/[\u00a0\u202f]/g, ' ')

describe('sidebar values', () => {
  let restore: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    restore = stubLayout()
  })
  afterEach(() => {
    cleanup()
    restore()
  })

  it('FEAT-ACCOUNTS-AC8: Checking row shows €3,180.25', async () => {
    await open()
    expect(row(/^Checking/).textContent).toContain('€3,180.25')
  })

  it('rows show the type icon', async () => {
    await open()
    expect(
      row(/^Checking/)
        .querySelector('[data-icon]')
        ?.getAttribute('data-icon'),
    ).toBe('landmark')
    expect(
      row(/^Groceries/)
        .querySelector('[data-icon]')
        ?.getAttribute('data-icon'),
    ).toBe('tag')
    expect(
      row(/^Credit card/)
        .querySelector('[data-icon]')
        ?.getAttribute('data-icon'),
    ).toBe('credit-card')
  })

  it('FEAT-ACCOUNTS-AC9: category header reads "Categories · This month" and "None" hides category amounts', async () => {
    const { periods } = await open()
    expect(row(/^Categories · This month/)).toBeTruthy()
    expect(row(/^Groceries/).textContent).toContain('€412.80')
    expect(periods.at(-1)).toBe('this_month')
    usePrefsStore().set('categoryTotals', 'this_year')
    await settle()
    expect(row(/^Categories · This year/)).toBeTruthy()
    expect(periods.at(-1)).toBe('this_year')
    usePrefsStore().set('categoryTotals', 'none')
    await settle()
    expect(periods.at(-1)).toBe('none')
    expect(row(/^Categories$/)).toBeTruthy()
    expect(row(/^Groceries/).textContent).not.toContain('€')
  })

  it('FEAT-ACCOUNTS-AC11: Accounts header shows net worth; a missing USD price marks it incomplete', async () => {
    await open()
    expect(row(/^Accounts/).textContent).toContain('€3,787.85')
    expect(within(row(/^Accounts/)).queryByRole('img')).toBeNull()
    cleanup()
    await open(balances({ incomplete: true }))
    const header = row(/^Accounts/)
    expect(header.textContent).toContain('€2,867.85')
    expect(norm(within(header).getByRole('img').getAttribute('aria-label'))).toBe(
      'Not included in this total: USD 1,000.00',
    )
  })

  it('FEAT-ACCOUNTS-AC10: investment tooltip, stale marker and missing price', async () => {
    await open()
    const fund = row(/^World fund/)
    expect(fund.textContent).toContain('€1,000.00')
    expect(norm(fund.textContent)).toContain('5.0000 VWCE × €200.00, Nov 28, 2026')
    cleanup()
    await open(
      balances({
        vwce: {
          kind: 'valued',
          valuation: { status: 'stale', amount: m('1000.00'), prices_used: [] },
          holding: {
            quantity: m('5.0000', VWCE),
            unit_price: m('200', EUR),
            price_date: '2026-10-28',
          },
        },
      }),
    )
    expect(
      norm(
        within(row(/^World fund/))
          .getByRole('img')
          .getAttribute('aria-label'),
      ),
    ).toBe('The price is from Oct 28, 2026.')
    cleanup()
    await open(
      balances({
        vwce: {
          kind: 'valued',
          valuation: { status: 'missing', amount: null, prices_used: [] },
          holding: { quantity: m('5.0000', VWCE), unit_price: null, price_date: null },
        },
      }),
    )
    const missing = row(/^World fund/)
    expect(missing.textContent).toContain('—')
    expect(within(missing).getByRole('img').getAttribute('aria-label')).toBe(
      'No price for VWCE. Add a price.',
    )
    // FEAT-PRICES-AC14: the marker leads to the commodity's row in Update prices.
    expect(within(missing).getByRole('link').getAttribute('href')).toBe(`/prices?focus=${VWCE}`)
  })

  it('the book menu lists Show book history after Settings', async () => {
    const { router } = await mountShell({ path: '/overview' })
    await userEvent.click(screen.getByRole('button', { name: /Household/ }))
    await settle()
    // A menu item's text ends with its shortcut, if it has one.
    const labels = screen.getAllByRole('menuitem').map((m) => m.textContent.trim())
    const at = (label: string) => labels.findIndex((l) => l.startsWith(label))
    expect(at('Settings')).toBeGreaterThanOrEqual(0)
    expect(at('Show book history')).toBe(at('Settings') + 1)
    await userEvent.click(screen.getByRole('menuitem', { name: /^Show book history/ }))
    await settle()
    expect(router.currentRoute.value.path).toBe('/history')
  })

  it('the book menu lists Securities after Update prices, and G then S opens them', async () => {
    const { router } = await mountShell({ path: '/overview' })
    await userEvent.click(screen.getByRole('button', { name: /Household/ }))
    await settle()
    const labels = screen.getAllByRole('menuitem').map((m) => m.textContent.trim())
    const at = (label: string) => labels.findIndex((l) => l.startsWith(label))
    expect(at('Securities')).toBe(at('Update prices') + 1)
    await userEvent.keyboard('{Escape}')
    await settle()
    await userEvent.keyboard('gs')
    await settle()
    expect(router.currentRoute.value.path).toBe('/securities')
  })
})

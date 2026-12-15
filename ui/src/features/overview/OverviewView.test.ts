import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { KuduCashError } from '@/api/errors'
import type {
  OverviewAttentionDto,
  OverviewFigureDto,
  OverviewFigureResultDto,
} from '@/api/generated/types'
import { resultRow } from '@/features/search/testing'
import { ACCOUNTS, mountShell, settle, stubLayout } from '@/test/shell'
import { expectNoForbiddenTerm } from '@/test/terms'
import { overviewFallback } from './add-transaction'
import { noAttention, overviewHandlers } from './testing'

const EUR = 'c-eur'
const money = (amount: string) => ({ amount, commodity: EUR })
const exact = (amount: string) => ({
  status: 'exact' as const,
  known: money(amount),
  unconverted: [],
  prices_used: [],
})
const figures: Record<OverviewFigureDto, OverviewFigureResultDto> = {
  net_worth: {
    kind: 'net_worth',
    today: exact('3180.25'),
    change: exact('120.00'),
    points: [exact('3000.00'), exact('3180.25')],
  },
  income_spending: {
    kind: 'income_spending',
    income: exact('2000.00'),
    spending: exact('800.00'),
    difference: exact('1200.00'),
  },
  top_spending: { kind: 'top_spending', categories: [], total: exact('0.00'), category: null },
}
const recent = [resultRow('t1', 'Rent'), resultRow('t2', 'Groceries')]
const attention: OverviewAttentionDto = {
  ...noAttention,
  reconciliations: [{ account: 'checking', statement_date: '2026-11-30' }],
}

let restore = () => {}
beforeEach(() => {
  localStorage.clear()
  restore = stubLayout()
})
afterEach(() => {
  cleanup()
  restore()
})

const never = () => new Promise<never>(() => {})
const failure = new KuduCashError('internal.unexpected', {})

describe('OverviewView', () => {
  it('FEAT-OVERVIEW-AC10: a book without transactions shows the empty state with Add transaction and Import…, and no key figures', async () => {
    await mountShell({ path: '/overview', handlers: overviewHandlers() })
    expect(screen.getByText('Add your first transaction, or import a bank statement.')).toBeTruthy()
    expect(screen.getAllByRole('button', { name: 'Add transaction' }).length).toBeGreaterThan(0)
    expect(screen.getAllByRole('button', { name: /^Import/ }).length).toBeGreaterThan(0)
    expect(screen.queryByRole('heading', { name: 'Net worth' })).toBeNull()
    expect(screen.queryByRole('heading', { name: 'Recently added' })).toBeNull()
  })

  it('FEAT-OVERVIEW-AC10: in an empty book Needs attention still shows its items', async () => {
    await mountShell({ path: '/overview', handlers: overviewHandlers({ attention }) })
    expect(screen.getByText('Add your first transaction, or import a bank statement.')).toBeTruthy()
    expect(screen.getByRole('heading', { name: 'Needs attention' })).toBeTruthy()
    expect(screen.queryByRole('heading', { name: 'Net worth' })).toBeNull()
  })

  it('FEAT-OVERVIEW-AC10: with accounts but no Asset the action reads Add an account', async () => {
    const liabilityOnly = ACCOUNTS.filter((a) => a.class !== 'asset')
    await mountShell({
      path: '/overview',
      handlers: overviewHandlers({
        list_accounts: (r) => ({
          total: liabilityOnly.length,
          offset: r.offset,
          rows: liabilityOnly,
        }),
      }),
    })
    expect(screen.getAllByRole('button', { name: 'Add an account' }).length).toBeGreaterThan(0)
    expect(screen.queryByRole('button', { name: 'Add transaction' })).toBeNull()
  })

  it('FEAT-OVERVIEW-AC16: with Category totals This year the figures are asked for the year and read "This year"', async () => {
    localStorage.setItem('kuducash.prefs.v1', JSON.stringify({ categoryTotals: 'this_year' }))
    const { client, router } = await mountShell({
      path: '/overview',
      handlers: overviewHandlers({
        figures: {
          ...figures,
          top_spending: {
            kind: 'top_spending',
            categories: [{ account: 'checking', total: exact('900.00') }],
            total: exact('900.00'),
            category: null,
          },
        },
        recent,
      }),
    })
    const asked = client.calls.filter((c) => c.name === 'overview_figures')
    expect(asked).toHaveLength(3)
    for (const c of asked) expect((c.request as { period: string }).period).toBe('this_year')
    expect(screen.getByRole('heading', { name: 'This year' })).toBeTruthy()
    expect(screen.getByRole('heading', { name: 'Top spending this year' })).toBeTruthy()
    expect(screen.queryByRole('heading', { name: 'This month' })).toBeNull()
    expect(screen.getByText('+€120.00 this year')).toBeTruthy()
    const tile = screen.getByRole('heading', { name: 'Top spending this year' }).closest('section')!
    await userEvent.setup().click(within(tile).getByRole('link'))
    await settle()
    const q = router.currentRoute.value
    expect(q.path).toBe('/reports/where-the-money-goes')
    expect(q.query.period).toBe('this_year')
    expect(q.query.side).toBe('spending')
  })

  it('FEAT-OVERVIEW-AC18: Top spending drilled into a category opens Where the money goes with that category', async () => {
    const { router } = await mountShell({
      path: '/overview',
      handlers: overviewHandlers({
        figures: {
          ...figures,
          top_spending: {
            kind: 'top_spending',
            categories: [{ account: 'checking', total: exact('950.00') }],
            total: exact('1562.80'),
            category: 'groceries',
          },
        },
        recent,
      }),
    })
    const tile = screen
      .getByRole('heading', { name: 'Top spending this month' })
      .closest('section')!
    await userEvent.setup().click(within(tile).getByRole('link'))
    await settle()
    const q = router.currentRoute.value
    expect(q.path).toBe('/reports/where-the-money-goes')
    expect(q.query).toEqual({
      period: 'custom',
      from: '2026-12',
      to: '2026-12',
      side: 'spending',
      category: 'groceries',
    })
  })

  it('FEAT-OVERVIEW-AC17: with Category totals None the figures are those of This month', async () => {
    localStorage.setItem('kuducash.prefs.v1', JSON.stringify({ categoryTotals: 'none' }))
    const { client } = await mountShell({
      path: '/overview',
      handlers: overviewHandlers({ figures, recent }),
    })
    const asked = client.calls.filter((c) => c.name === 'overview_figures')
    expect(asked).toHaveLength(3)
    for (const c of asked) expect((c.request as { period: string }).period).toBe('this_month')
    expect(screen.getByRole('heading', { name: 'This month' })).toBeTruthy()
    expect(screen.getByRole('heading', { name: 'Top spending this month' })).toBeTruthy()
    expect(screen.getByText('+€120.00 this month')).toBeTruthy()
  })

  it('FEAT-OVERVIEW-AC12: the figures fail, each tile shows Try again; Needs attention and Recently added still render and work', async () => {
    const { router } = await mountShell({
      path: '/overview',
      handlers: overviewHandlers({
        figures: { net_worth: failure, income_spending: failure, top_spending: failure },
        attention,
        recent,
      }),
    })
    expect(screen.getAllByText("This figure couldn't be loaded.")).toHaveLength(3)
    const tiles = ['Net worth', 'This month', 'Top spending this month']
    for (const title of tiles) {
      const tile = screen.getByRole('heading', { name: title }).closest('section')!
      expect(within(tile).getByRole('button', { name: 'Try again' })).toBeTruthy()
    }
    expect(screen.getByRole('heading', { name: 'Needs attention' })).toBeTruthy()
    expect(screen.getByRole('heading', { name: 'Recently added' })).toBeTruthy()
    await userEvent.setup().click(screen.getByRole('button', { name: 'Show all transactions' }))
    await settle()
    expect(router.currentRoute.value.path).toBe('/search')
  })

  it('FEAT-OVERVIEW-AC13: figures pending show three skeletons while Needs attention and Recently added are shown', async () => {
    const { container } = await mountShell({
      path: '/overview',
      handlers: overviewHandlers({ attention, recent, overview_figures: never }),
    })
    expect(container.querySelectorAll('.figure-tile[aria-busy="true"]')).toHaveLength(3)
    expect(container.querySelector('.overview[aria-busy]')).toBeNull()
    expect(screen.getByRole('heading', { name: 'Needs attention' })).toBeTruthy()
    expect(screen.getByRole('heading', { name: 'Recently added' })).toBeTruthy()
  })

  it('FEAT-OVERVIEW-AC14: keyboard only, Tab visits the header action, the tiles, the attention actions, the recent table and Show all transactions; Enter on a tile navigates', async () => {
    const { router } = await mountShell({
      path: '/overview',
      handlers: overviewHandlers({ figures, attention, recent }),
    })
    const user = userEvent.setup()
    const main = screen.getByRole('main')
    screen.getByRole('heading', { level: 1, name: 'Overview' }).focus()
    const order: string[] = []
    for (let i = 0; i < 40; i++) {
      await user.tab()
      const el = document.activeElement as HTMLElement
      if (!main.contains(el)) break
      order.push(el.getAttribute('aria-label') ?? el.textContent)
    }
    const at = (re: RegExp) => order.findIndex((s) => re.test(s))
    const sequence = [
      at(/^Add transaction/),
      at(/^Net worth/),
      at(/^This month/),
      at(/^Top spending/),
      at(/^Continue/),
      at(/^Recently added$/),
      at(/^Show all transactions/),
    ]
    expect(sequence.every((i) => i >= 0)).toBe(true)
    expect([...sequence].sort((a, b) => a - b)).toEqual(sequence)
    expectNoForbiddenTerm(document.body.textContent)

    await user.click(document.body)
    const link = screen.getByRole('link', { name: /^Net worth/ })
    link.focus()
    await user.keyboard('{Enter}')
    await settle()
    expect(router.currentRoute.value.path).toBe('/reports/net-worth')
    expect(router.currentRoute.value.query.period).toBe('last_12_months')
  })

  it('FEAT-OVERVIEW-AC11: N on Overview with no register shown opens the first Asset account register', async () => {
    const { router } = await mountShell({
      path: '/overview',
      handlers: overviewHandlers({ recent }),
    })
    const first = overviewFallback(ACCOUNTS, 'en')
    expect(first.kind).toBe('register')
    await userEvent.setup().keyboard('N')
    await settle()
    const account = first.kind === 'register' ? first.account : ''
    expect(router.currentRoute.value.path).toBe('/accounts/' + account)
  })
})

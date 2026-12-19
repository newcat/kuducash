import { VueQueryPlugin } from '@tanstack/vue-query'
import { cleanup, render, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it } from 'vitest'
import { computed, defineComponent, h, type Component } from 'vue'
import { createMemoryHistory, createRouter } from 'vue-router'
import { clientKey } from '@/api'
import { KuduCashError } from '@/api/errors'
import type { OverviewFigureResultDto } from '@/api/generated/types'
import { createMockClient, type MockHandlers } from '@/api/mock'
import { createQueryClient } from '@/api/queries'
import { formatKey } from '@/i18n/context'
import { createKuduCashI18n } from '@/i18n'
import { agg } from '@/features/reports/testing'
import { ACCOUNTS, settle } from '@/test/shell'
import NetWorthTile from './NetWorthTile.vue'
import Sparkline from './Sparkline.vue'
import IncomeSpendingTile from './IncomeSpendingTile.vue'
import TopSpendingTile from './TopSpendingTile.vue'
import { overviewHandlers } from './testing'

const TODAY = '2026-12-14'
const VWCE = { amount: '10.0000', commodity: 'vwce-id' }
const named = (id: string, name: string) => ({ ...ACCOUNTS[0]!, id, name })
const accounts = [
  named('housing', 'Housing'),
  named('groceries2', 'Groceries'),
  named('transport', 'Transport'),
]

async function mountTile(
  tile: Component,
  handlers: MockHandlers = {},
  period: 'this_month' | 'this_year' = 'this_month',
) {
  const client = createMockClient(
    {
      ...handlers,
      list_accounts: (r) => ({ total: accounts.length, offset: r.offset, rows: accounts }),
    },
    'web',
  )
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [{ path: '/:p(.*)*', component: { render: () => null } }],
  })
  await router.push('/overview')
  const ctx = computed(() => ({
    language: 'en' as const,
    formats: 'en-US',
    dateFormat: 'region' as const,
    firstDay: 'region' as const,
    defaultCurrency: 'EUR',
  }))
  const Host = defineComponent({ render: () => h(tile, { today: TODAY, period }) })
  const result = render(Host, {
    global: {
      plugins: [
        router,
        createKuduCashI18n('en'),
        [VueQueryPlugin, { queryClient: createQueryClient() }],
      ],
      provide: { [clientKey as symbol]: client, [formatKey as symbol]: ctx },
    },
  })
  await settle()
  return { ...result, router, client }
}

const points = (last = '2900.10', prev = '2480.00') => [
  ...Array.from({ length: 10 }, (_, i) => agg(String(2000 + i * 50) + '.00')),
  agg(prev),
  agg(last),
]
const netWorth = (over: Partial<Extract<OverviewFigureResultDto, { kind: 'net_worth' }>> = {}) =>
  ({
    kind: 'net_worth',
    today: agg('2900.10'),
    change: agg('420.10'),
    points: points(),
    ...over,
  }) as OverviewFigureResultDto
const incomeSpending = (income: string, spending: string, difference: string) =>
  ({
    kind: 'income_spending',
    income: agg(income),
    spending: agg(spending),
    difference: agg(difference),
  }) as OverviewFigureResultDto
const top = (totals: [string, string][], category: string | null = null) =>
  ({
    kind: 'top_spending',
    categories: totals.map(([account, amount]) => ({ account, total: agg(amount) })),
    total: agg('2379.90'),
    category,
  }) as OverviewFigureResultDto

describe('figure tiles', () => {
  afterEach(cleanup)

  it('FEAT-OVERVIEW-AC1: Net worth shows €2,900.10 and "+€420.10 this month", 12-point sparkline, links to Net worth Last 12 months', async () => {
    const { container } = await mountTile(
      NetWorthTile,
      overviewHandlers({ figures: { net_worth: netWorth() } }),
    )
    const link = screen.getByRole('link')
    expect(link.textContent).toContain('€2,900.10')
    expect(link.textContent).toContain('+€420.10 this month')
    expect(link.getAttribute('href')).toBe('/reports/net-worth?period=last_12_months')
    const path = container.querySelector('svg path')
    expect(path?.getAttribute('d')?.match(/[ML]/g)).toHaveLength(12)
  })

  it('FEAT-OVERVIEW-AC4: Net worth shows the warning icon with the incomplete tooltip', async () => {
    const { container } = await mountTile(
      NetWorthTile,
      overviewHandlers({
        figures: {
          net_worth: netWorth({
            today: agg('2900.10', 'missing', { unconverted: [VWCE] }),
          }),
        },
      }),
    )
    expect(container.querySelector('[data-testid="figure-marker"]')).not.toBeNull()
    expect(screen.getByRole('link').getAttribute('aria-label')).toContain('Not included in')
  })

  it('FEAT-OVERVIEW-AC12: a tile of an empty book has a title and no link', async () => {
    await mountTile(NetWorthTile, overviewHandlers())
    expect(screen.getByRole('heading', { name: 'Net worth' })).toBeTruthy()
    expect(screen.queryByRole('link')).toBeNull()
  })

  it('FEAT-OVERVIEW-AC2: This month shows "Saved €620.10" and "Income €3,000.00 · Spending €2,379.90"', async () => {
    await mountTile(
      IncomeSpendingTile,
      overviewHandlers({
        figures: { income_spending: incomeSpending('3000.00', '2379.90', '620.10') },
      }),
    )
    const link = screen.getByRole('link')
    expect(link.textContent).toContain('Saved €620.10')
    expect(link.textContent).toContain('Income €3,000.00 · Spending €2,379.90')
    expect(link.getAttribute('href')).toBe('/reports/income-and-spending?period=last_12_months')
  })

  it('FEAT-OVERVIEW-AC14: the link text keeps the value and its context apart, as words of its name', async () => {
    await mountTile(
      IncomeSpendingTile,
      overviewHandlers({
        figures: { income_spending: incomeSpending('3000.00', '2379.90', '620.10') },
      }),
    )
    const link = screen.getByRole('link')
    expect(link.textContent.replace(/\s+/g, ' ')).toContain('Saved €620.10 Income €3,000.00')
    expect(link.getAttribute('aria-label')).toBe(
      'This month: Saved €620.10, Income €3,000.00 · Spending €2,379.90',
    )
  })

  it('FEAT-OVERVIEW-AC2: a loss reads "Spent €80.00 more than you earned" with no danger class', async () => {
    const { container } = await mountTile(
      IncomeSpendingTile,
      overviewHandlers({
        figures: { income_spending: incomeSpending('100.00', '180.00', '-80.00') },
      }),
    )
    expect(screen.getByRole('link').textContent).toContain('Spent €80.00 more than you earned')
    expect(container.querySelector('[class*="danger"]')).toBeNull()
  })

  it('FEAT-OVERVIEW-AC3: Top spending lists Housing, Groceries, Transport with bars 100 %, 43.45 %, 12.63 %', async () => {
    const { container } = await mountTile(
      TopSpendingTile,
      overviewHandlers({
        figures: {
          top_spending: top([
            ['housing', '1000.00'],
            ['groceries2', '434.50'],
            ['transport', '126.30'],
          ]),
        },
      }),
    )
    const link = screen.getByRole('link')
    const rows = within(link).getAllByRole('listitem')
    expect(rows.map((r) => r.textContent)).toEqual([
      expect.stringContaining('Housing'),
      expect.stringContaining('Groceries'),
      expect.stringContaining('Transport'),
    ])
    expect(rows[0]?.textContent).toContain('€1,000.00')
    const bars = [...container.querySelectorAll<HTMLElement>('[data-testid="bar"]')]
    expect(bars.map((b) => b.style.inlineSize)).toEqual(['100%', '43.45%', '12.63%'])
    expect(link.getAttribute('href')).toBe(
      '/reports/where-the-money-goes?period=custom&from=2026-12&to=2026-12&side=spending',
    )
  })

  it('FEAT-OVERVIEW-AC3: without spending it reads "No spending this month yet."', async () => {
    await mountTile(TopSpendingTile, overviewHandlers({ figures: { top_spending: top([]) } }))
    expect(screen.getByRole('link').textContent).toContain('No spending this month yet.')
  })

  it('FEAT-OVERVIEW-AC12: a failing figure shows Try again, which refetches', async () => {
    let fail = true
    const { client } = await mountTile(
      NetWorthTile,
      overviewHandlers({
        overview_figures: () => {
          if (fail) throw new KuduCashError('storage.sqlite')
          return netWorth()
        },
      }),
    )
    expect(screen.queryByRole('link')).toBeNull()
    fail = false
    await userEvent.setup().click(screen.getByRole('button', { name: 'Try again' }))
    await settle()
    expect(screen.getByRole('link').textContent).toContain('€2,900.10')
    expect(client.calls.filter((c) => c.name === 'overview_figures').length).toBeGreaterThan(1)
  })

  it('FEAT-OVERVIEW-AC14: each tile is one link whose accessible name reads its content; the sparkline svg is aria-hidden', async () => {
    const { container } = await mountTile(
      NetWorthTile,
      overviewHandlers({ figures: { net_worth: netWorth() } }),
    )
    expect(screen.getAllByRole('link')).toHaveLength(1)
    const name = screen.getByRole('link').getAttribute('aria-label') ?? ''
    expect(name).toContain('Net worth')
    expect(name).toContain('€2,900.10')
    expect(name).toContain('+€420.10 this month')
    expect(container.querySelector('svg')?.getAttribute('aria-hidden')).toBe('true')
  })

  it('FEAT-OVERVIEW-AC4: a stale Net worth shows the icon with the stale tooltip text', async () => {
    const { container } = await mountTile(
      NetWorthTile,
      overviewHandlers({
        figures: {
          net_worth: netWorth({
            today: agg('2900.10', 'stale', {
              prices_used: [{ id: 'p1', date: '2026-11-02', inverse: false }],
            }),
          }),
        },
      }),
    )
    expect(container.querySelector('[data-testid="figure-marker"]')).not.toBeNull()
    expect(screen.getByRole('link').getAttribute('aria-label')).toContain('Nov 2, 2026')
  })

  it('FEAT-OVERVIEW-AC4: Top spending marks an incomplete month total with no incomplete category', async () => {
    const { container } = await mountTile(
      TopSpendingTile,
      overviewHandlers({
        figures: {
          top_spending: {
            ...(top([['housing', '1000.00']]) as object),
            total: agg('2379.90', 'missing', { unconverted: [VWCE] }),
          } as OverviewFigureResultDto,
        },
      }),
    )
    expect(container.querySelector('[data-testid="figure-marker"]')).not.toBeNull()
  })

  it('a decrease uses no positive tint', async () => {
    const { container } = await mountTile(
      NetWorthTile,
      overviewHandlers({ figures: { net_worth: netWorth({ change: agg('-35.00') }) } }),
    )
    expect(screen.getByRole('link').textContent).toContain('€35.00 this month')
    expect(container.querySelector('.figure-change--positive')).toBeNull()
  })

  it('an increase uses the positive tint', async () => {
    const { container } = await mountTile(
      NetWorthTile,
      overviewHandlers({ figures: { net_worth: netWorth() } }),
    )
    expect(container.querySelector('.figure-change--positive')).not.toBeNull()
  })
})

describe('figure tiles of the year', () => {
  afterEach(cleanup)

  it('FEAT-OVERVIEW-AC16: Net worth reads "+€900.10 this year" with the same 12 points, in the accessible name too', async () => {
    const { container, client } = await mountTile(
      NetWorthTile,
      overviewHandlers({ figures: { net_worth: netWorth({ change: agg('900.10') }) } }),
      'this_year',
    )
    const link = screen.getByRole('link')
    expect(link.textContent).toContain('+€900.10 this year')
    expect(link.getAttribute('aria-label')).toContain('+€900.10 this year')
    expect(link.getAttribute('href')).toBe('/reports/net-worth?period=last_12_months')
    expect(container.querySelector('svg path')?.getAttribute('d')?.match(/[ML]/g)).toHaveLength(12)
    expect(client.calls.find((c) => c.name === 'overview_figures')?.request).toMatchObject({
      period: 'this_year',
    })
  })

  it('FEAT-OVERVIEW-AC16: the second tile is titled "This year" and keeps its values and link', async () => {
    await mountTile(
      IncomeSpendingTile,
      overviewHandlers({
        figures: { income_spending: incomeSpending('36000.00', '30500.00', '5500.00') },
      }),
      'this_year',
    )
    expect(screen.getByRole('heading', { name: 'This year' })).toBeTruthy()
    const link = screen.getByRole('link')
    expect(link.textContent).toContain('Saved €5,500.00')
    expect(link.textContent).toContain('Income €36,000.00 · Spending €30,500.00')
    expect(link.getAttribute('aria-label')).toContain('This year: Saved €5,500.00')
    expect(link.getAttribute('href')).toBe('/reports/income-and-spending?period=last_12_months')
  })

  it('FEAT-OVERVIEW-AC16: Top spending this year links to Where the money goes, Spending, This year', async () => {
    await mountTile(
      TopSpendingTile,
      overviewHandlers({ figures: { top_spending: top([['housing', '1000.00']]) } }),
      'this_year',
    )
    expect(screen.getByRole('heading', { name: 'Top spending this year' })).toBeTruthy()
    const link = screen.getByRole('link')
    expect(link.getAttribute('aria-label')).toContain('Top spending this year: Housing')
    expect(link.getAttribute('href')).toBe(
      '/reports/where-the-money-goes?period=this_year&side=spending',
    )
  })

  it('FEAT-OVERVIEW-AC18: a drilled-into category is part of the link', async () => {
    await mountTile(
      TopSpendingTile,
      overviewHandlers({ figures: { top_spending: top([['housing', '1000.00']], 'groceries') } }),
      'this_year',
    )
    expect(screen.getByRole('link').getAttribute('href')).toBe(
      '/reports/where-the-money-goes?period=this_year&side=spending&category=groceries',
    )
  })

  it('FEAT-OVERVIEW-AC16: without spending it reads "No spending this year yet."', async () => {
    await mountTile(
      TopSpendingTile,
      overviewHandlers({ figures: { top_spending: top([]) } }),
      'this_year',
    )
    expect(screen.getByRole('link').textContent).toContain('No spending this year yet.')
    expect(screen.getByRole('link').getAttribute('aria-label')).toContain(
      'No spending this year yet.',
    )
  })
})

describe('Sparkline', () => {
  afterEach(cleanup)

  it('Sparkline breaks the line at an incomplete point', () => {
    const values = ['1', '2', '3', null, '5', '6', '7', '8', '9', '10', '11', '12']
    const { container } = render(Sparkline, { props: { values } })
    const paths = container.querySelectorAll('path')
    expect(paths).toHaveLength(2)
    expect(paths[0]?.getAttribute('d')?.match(/[ML]/g)).toHaveLength(3)
    expect(paths[1]?.getAttribute('d')?.match(/[ML]/g)).toHaveLength(8)
  })

  it('a flat line draws in the middle and an isolated point as a dot', () => {
    const { container } = render(Sparkline, { props: { values: ['5', null, '5'] } })
    expect(container.querySelectorAll('circle')).toHaveLength(2)
  })
})

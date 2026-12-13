import { VueQueryPlugin } from '@tanstack/vue-query'
import { cleanup, render, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it } from 'vitest'
import { computed, defineComponent, h, type Component } from 'vue'
import { createMemoryHistory, createRouter } from 'vue-router'
import { clientKey } from '@/api'
import { OcashError } from '@/api/errors'
import type { OverviewFigureResultDto } from '@/api/generated/types'
import { createMockClient, type MockHandlers } from '@/api/mock'
import { createQueryClient } from '@/api/queries'
import { formatKey } from '@/i18n/context'
import { createOcashI18n } from '@/i18n'
import { agg } from '@/features/reports/testing'
import { ACCOUNTS, settle } from '@/test/shell'
import NetWorthTile from './NetWorthTile.vue'
import Sparkline from './Sparkline.vue'
import ThisMonthTile from './ThisMonthTile.vue'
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

async function mountTile(tile: Component, handlers: MockHandlers = {}) {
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
  const Host = defineComponent({ render: () => h(tile, { today: TODAY }) })
  const result = render(Host, {
    global: {
      plugins: [
        router,
        createOcashI18n('en'),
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
const thisMonth = (income: string, spending: string, difference: string) =>
  ({
    kind: 'this_month',
    income: agg(income),
    spending: agg(spending),
    difference: agg(difference),
  }) as OverviewFigureResultDto
const top = (totals: [string, string][]) =>
  ({
    kind: 'top_spending',
    categories: totals.map(([account, amount]) => ({ account, total: agg(amount) })),
    total: agg('2379.90'),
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
    const user = userEvent.setup()
    await user.hover(container.querySelector('[data-testid="figure-marker"]') as Element)
    expect(await screen.findAllByText(/Not included in/)).not.toHaveLength(0)
  })

  it('FEAT-OVERVIEW-AC2: This month shows "Saved €620.10" and "Income €3,000.00 · Spending €2,379.90"', async () => {
    await mountTile(
      ThisMonthTile,
      overviewHandlers({ figures: { this_month: thisMonth('3000.00', '2379.90', '620.10') } }),
    )
    const link = screen.getByRole('link')
    expect(link.textContent).toContain('Saved €620.10')
    expect(link.textContent).toContain('Income €3,000.00 · Spending €2,379.90')
    expect(link.getAttribute('href')).toBe('/reports/income-and-spending?period=last_12_months')
  })

  it('FEAT-OVERVIEW-AC2: a loss reads "Spent €80.00 more than you earned" with no danger class', async () => {
    const { container } = await mountTile(
      ThisMonthTile,
      overviewHandlers({ figures: { this_month: thisMonth('100.00', '180.00', '-80.00') } }),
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
          if (fail) throw new OcashError('storage.sqlite')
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
    const user = userEvent.setup()
    await user.hover(container.querySelector('[data-testid="figure-marker"]') as Element)
    expect(await screen.findAllByText(/Nov 2, 2026/)).not.toHaveLength(0)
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

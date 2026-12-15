import { cleanup, screen, waitFor } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { NetWorthResultDto, ReportRequest } from '@/api/generated/types'
import { KuduCashError } from '@/api/errors'
import { mountShell, settle, stubLayout } from '@/test/shell'
import { expectNoForbiddenTerm } from '@/test/terms'
import { agg, netWorthReady, nwPoint, reportHandlers } from './testing'

// The chart's accessible name carries the first and last month of the response on screen.
const shown = () =>
  document.querySelector('[aria-roledescription="chart"]')?.getAttribute('aria-label')

describe('ReportsView', () => {
  let restore: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    restore = stubLayout()
  })
  afterEach(() => {
    cleanup()
    restore()
    vi.useRealTimers()
  })

  it('names the tab list "Reports"', async () => {
    await mountShell({ path: '/reports/net-worth', handlers: reportHandlers() })
    expect(screen.getByRole('tablist', { name: 'Reports' })).toBeTruthy()
  })

  it('shows the header, the four tabs, the period, the toggle and the currency', async () => {
    await mountShell({ path: '/reports/net-worth', handlers: reportHandlers() })
    expect(screen.getByRole('heading', { level: 1 }).textContent).toBe('Reports')
    expect(screen.getAllByRole('tab').map((t) => t.textContent.trim())).toEqual([
      'Net worth',
      'Income and spending',
      'Where the money goes',
      'Spending over time',
    ])
    expect(screen.getByRole('combobox', { name: 'Period' }).textContent).toContain('Last 12 months')
    expect(screen.getByRole('radio', { name: 'Chart' })).toBeTruthy()
    expect(screen.getByText('All amounts in EUR')).toBeTruthy()
    expectNoForbiddenTerm(document.body.textContent)
    // The sidebar marks Reports current on every report route.
    expect(screen.getByRole('link', { name: 'Reports' }).className).toContain(
      'sidebar__area--current',
    )
  })

  it('asks the core with the period and the device date, in every request', async () => {
    const { client } = await mountShell({
      path: '/reports/income-and-spending?period=last_year',
      handlers: reportHandlers(),
    })
    const asked = client.calls.filter((c) => c.name === 'report_income_and_spending')
    expect(asked).toHaveLength(1)
    const r = asked[0]?.request as ReportRequest
    expect(r.period).toEqual({ kind: 'last_year' })
    expect(r.today).toMatch(/^\d{4}-\d{2}-\d{2}$/)
  })

  it('switching tabs keeps the period', async () => {
    const { router } = await mountShell({
      path: '/reports/net-worth?period=custom&from=2025-03&to=2026-02',
      handlers: reportHandlers(),
    })
    const user = userEvent.setup()
    await user.click(screen.getByRole('tab', { name: 'Spending over time' }))
    await settle()
    expect(router.currentRoute.value.path).toBe('/reports/spending-over-time')
    expect(router.currentRoute.value.query).toEqual({
      period: 'custom',
      from: '2025-03',
      to: '2026-02',
    })
  })

  it('FEAT-REPORTS-BASIC-AC13: chart/table choice persists when switching reports', async () => {
    await mountShell({ path: '/reports/net-worth', handlers: reportHandlers() })
    const user = userEvent.setup()
    await user.click(screen.getByRole('radio', { name: 'Table' }))
    await user.click(screen.getByRole('tab', { name: 'Income and spending' }))
    await settle()
    expect(screen.getByRole('radio', { name: 'Table' }).getAttribute('aria-checked')).toBe('true')
    expect(
      (JSON.parse(localStorage.getItem('kuducash.prefs.v1') ?? '{}') as { reportView: string })
        .reportView,
    ).toBe('table')
  })

  it('FEAT-REPORTS-BASIC-AC17: fiscal entries are offered only with fiscal_year_start 04-01', async () => {
    const user = userEvent.setup()
    await mountShell({ path: '/reports/net-worth', handlers: reportHandlers() })
    await user.click(screen.getByRole('combobox', { name: 'Period' }))
    expect(screen.queryByRole('option', { name: 'This fiscal year' })).toBeNull()
    expect(screen.getByRole('option', { name: 'Last 3 years' })).toBeTruthy()
    cleanup()
    await mountShell({
      path: '/reports/net-worth',
      handlers: reportHandlers({ fiscalYearStart: '04-01' }),
    })
    await user.click(screen.getByRole('combobox', { name: 'Period' }))
    expect(screen.getByRole('option', { name: 'This fiscal year' })).toBeTruthy()
    expect(screen.getByRole('option', { name: 'Last fiscal year' })).toBeTruthy()
  })

  it('choosing a period changes the route, and Custom offers two months', async () => {
    const { router } = await mountShell({ path: '/reports/net-worth', handlers: reportHandlers() })
    const user = userEvent.setup()
    await user.click(screen.getByRole('combobox', { name: 'Period' }))
    await user.click(screen.getByRole('option', { name: 'Custom' }))
    await settle()
    expect(router.currentRoute.value.query['period']).toBe('custom')
    expect(screen.getByRole('combobox', { name: 'From month' })).toBeTruthy()
    expect(screen.getByRole('combobox', { name: 'To month' })).toBeTruthy()
  })

  it('late_response_of_old_period_is_not_shown', async () => {
    const pending: { period: string; resolve: () => void }[] = []
    const { router, queryClient } = await mountShell({
      path: '/reports/net-worth?period=this_year',
      handlers: reportHandlers({
        report_net_worth: (r) =>
          new Promise<NetWorthResultDto>((resolve) => {
            pending.push({
              period: r.period.kind,
              resolve: () => {
                const month = r.period.kind === 'this_year' ? '2026-01' : '2025-01'
                resolve(
                  netWorthReady([
                    nwPoint(month, agg('1.00'), agg('0.00'), agg('1.00')),
                    nwPoint('2026-12', agg('1.00'), agg('0.00'), agg('1.00')),
                  ]),
                )
              },
            })
          }),
      }),
    })
    await settle()
    await router.replace('/reports/net-worth?period=last_year')
    await settle()
    expect(pending.map((p) => p.period)).toEqual(['this_year', 'last_year'])
    // The newer period answers first, then the older one arrives late.
    pending[1]?.resolve()
    await settle()
    expect(shown()).toBe('Net worth, Jan 2025 to Dec 2026')
    pending[0]?.resolve()
    await settle()
    await waitFor(() => {
      expect(shown()).toBe('Net worth, Jan 2025 to Dec 2026')
    })
    // The late answer filled its own cache entry only.
    expect(
      queryClient.getQueryCache().findAll({ queryKey: ['report', 'report_net_worth'] }),
    ).toHaveLength(2)
  })
  it('FEAT-REPORTS-BASIC-AC15: empty book shows "Reports appear once you have transactions." with Add transaction', async () => {
    const empty = () => ({ kind: 'empty_book' }) as never
    for (const [path, name] of [
      ['net-worth', 'Net worth'],
      ['income-and-spending', 'Income and spending'],
      ['where-the-money-goes', 'Where the money goes'],
      ['spending-over-time', 'Spending over time'],
    ] as const) {
      await mountShell({
        path: `/reports/${path}`,
        handlers: reportHandlers({
          report_net_worth: empty,
          report_income_and_spending: empty,
          report_where_the_money_goes: empty,
          report_spending_over_time: empty,
        }),
      })
      expect(screen.getByRole('tab', { name }).getAttribute('data-state')).toBe('active')
      expect(screen.getByText('Reports appear once you have transactions.')).toBeTruthy()
      expect(screen.getByRole('button', { name: 'Add transaction' })).toBeTruthy()
      expect(document.querySelector('[aria-roledescription="chart"]')).toBeNull()
      cleanup()
    }
  })

  it('FEAT-REPORTS-BASIC-AC15: empty period shows "Nothing in this period." and Show all time sets period=all_time', async () => {
    const { router } = await mountShell({
      path: '/reports/net-worth?period=this_year',
      handlers: reportHandlers({
        report_net_worth: () => {
          const r = netWorthReady([nwPoint('2026-01', agg('0.00'), agg('0.00'), agg('0.00'))])
          if (r.kind === 'ready') r.report.empty_period = true
          return r
        },
      }),
    })
    expect(screen.getByText('Nothing in this period.')).toBeTruthy()
    expect(document.querySelector('[aria-roledescription="chart"]')).toBeNull()
    await userEvent.setup().click(screen.getByRole('button', { name: 'Show all time' }))
    await settle()
    expect(router.currentRoute.value.query['period']).toBe('all_time')
  })

  it('FEAT-REPORTS-BASIC-AC15: an empty all-time period offers no Show all time', async () => {
    await mountShell({
      path: '/reports/net-worth?period=all_time',
      handlers: reportHandlers({
        report_net_worth: () => {
          const r = netWorthReady([nwPoint('2026-01', agg('0.00'), agg('0.00'), agg('0.00'))])
          if (r.kind === 'ready') r.report.empty_period = true
          return r
        },
      }),
    })
    expect(screen.getByText('Nothing in this period.')).toBeTruthy()
    expect(screen.queryByRole('button', { name: 'Show all time' })).toBeNull()
  })

  it('a refused period shows a plain message and Show last 12 months drops period and category', async () => {
    const { router } = await mountShell({
      path: '/reports/where-the-money-goes?period=this_fiscal_year&category=gone',
      handlers: reportHandlers({
        report_where_the_money_goes: (r) => {
          if (r.period.kind === 'this_fiscal_year')
            throw new KuduCashError('report.fiscal_not_offered')
          return reportHandlers().report_where_the_money_goes?.(r) as never
        },
      }),
    })
    expect(screen.getByText("This period or category isn't available any more.")).toBeTruthy()
    expect(screen.queryByRole('button', { name: 'Try again' })).toBeNull()
    await userEvent.setup().click(screen.getByRole('button', { name: 'Show last 12 months' }))
    await settle()
    expect(router.currentRoute.value.query['period']).toBe('last_12_months')
    expect(router.currentRoute.value.query['category']).toBeUndefined()
    expect(screen.queryByText(/isn't available any more/)).toBeNull()
  })

  it('loading shows a skeleton, then KPending after 300 ms', async () => {
    const { router } = await mountShell({
      path: '/reports/net-worth',
      handlers: reportHandlers({ report_income_and_spending: () => new Promise(() => undefined) }),
    })
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    await router.push('/reports/income-and-spending')
    await vi.advanceTimersByTimeAsync(0)
    expect(document.querySelector('.k-skeleton')).not.toBeNull()
    // The skeleton has the chart's height, so nothing jumps when the chart arrives (9.3).
    expect(
      (document.querySelector('[data-testid="report-skeleton"]') as HTMLElement).style.blockSize,
    ).toBe('320px')
    expect(screen.queryByRole('status')).toBeNull()
    await vi.advanceTimersByTimeAsync(299)
    expect(screen.queryByRole('status')).toBeNull()
    await vi.advanceTimersByTimeAsync(2)
    expect(screen.getByRole('status')).toBeTruthy()
    expect(document.querySelector('.k-skeleton')).not.toBeNull()
  })

  it('error shows Try again and keeps the period', async () => {
    let broken = true
    const { router } = await mountShell({
      path: '/reports/income-and-spending?period=last_year',
      handlers: reportHandlers({
        report_income_and_spending: (r) => {
          if (broken) throw new KuduCashError('app.failed')
          return reportHandlers().report_income_and_spending?.(r) as never
        },
      }),
    })
    expect(
      screen.getByText("The report couldn't be loaded. Check the connection and try again."),
    ).toBeTruthy()
    expect(screen.getByRole('combobox', { name: 'Period' }).textContent).toContain('Last year')
    broken = false
    await userEvent.setup().click(screen.getByRole('button', { name: 'Try again' }))
    await settle()
    expect(screen.queryByText(/couldn't be loaded/)).toBeNull()
    expect(router.currentRoute.value.query['period']).toBe('last_year')
  })

  it('period change keeps the old chart dimmed', async () => {
    let hold = false
    const release: (() => void)[] = []
    const { router } = await mountShell({
      path: '/reports/net-worth?period=this_year',
      handlers: reportHandlers({
        report_net_worth: (r) =>
          hold
            ? new Promise<NetWorthResultDto>((resolve) => {
                release.push(() => {
                  resolve(
                    netWorthReady([nwPoint('2025-01', agg('1.00'), agg('0.00'), agg('1.00'))]),
                  )
                })
              })
            : netWorthReady([
                nwPoint(
                  r.period.kind === 'this_year' ? '2026-01' : '2025-01',
                  agg('1.00'),
                  agg('0.00'),
                  agg('1.00'),
                ),
              ]),
      }),
    })
    expect(document.querySelector('.report-state__old')).toBeNull()
    hold = true
    await router.replace('/reports/net-worth?period=last_year')
    await settle()
    expect(shown()).toContain('Jan 2026')
    expect(document.querySelector('.report-state__old')).not.toBeNull()
    release[0]?.()
    await settle()
    expect(document.querySelector('.report-state__old')).toBeNull()
    expect(shown()).toContain('Jan 2025')
  })

  it('a view left open past midnight asks with the new date after the window is used again', async () => {
    vi.useFakeTimers({ toFake: ['Date'], now: new Date(2026, 11, 12, 23, 59) })
    const { client } = await mountShell({ path: '/reports/net-worth', handlers: reportHandlers() })
    const todays = () =>
      client.calls
        .filter((c) => c.name === 'report_net_worth')
        .map((c) => (c.request as ReportRequest).today)
    expect(todays()).toEqual(['2026-12-12'])
    vi.setSystemTime(new Date(2026, 11, 13, 0, 1))
    window.dispatchEvent(new Event('focus'))
    await settle()
    expect(todays().at(-1)).toBe('2026-12-13')
  })
})

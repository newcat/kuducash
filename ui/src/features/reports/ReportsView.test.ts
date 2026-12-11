import { cleanup, screen, waitFor } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import type { NetWorthResultDto, ReportRequest } from '@/api/generated/types'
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
      (JSON.parse(localStorage.getItem('ocash.prefs.v1') ?? '{}') as { reportView: string })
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
})

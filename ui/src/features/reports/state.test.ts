import { cleanup } from '@testing-library/vue'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { mountShell, settle, stubLayout } from '@/test/shell'
import { reportHandlers } from './testing'
import { lastReportRoute, rememberReport } from './state'

describe('report state', () => {
  let restore: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    restore = stubLayout()
  })
  afterEach(() => {
    cleanup()
    restore()
  })

  it('opens Net worth the first time', () => {
    expect(lastReportRoute('book-1')).toBe('/reports/net-worth')
  })

  it('remembers the report and period per book', () => {
    rememberReport('book-1', 'spending-over-time', {
      period: { kind: 'custom', from: '2025-03', to: '2026-02' },
      side: 'spending',
      category: null,
    })
    expect(lastReportRoute('book-1')).toBe(
      '/reports/spending-over-time?period=custom&from=2025-03&to=2026-02',
    )
    expect(lastReportRoute('book-2')).toBe('/reports/net-worth')
  })

  it('ignores a stored report or period it cannot read', () => {
    localStorage.setItem(
      'kuducash.book.book-1.v1',
      JSON.stringify({ lastReport: 'evil', reportPeriod: { period: 'custom', from: 'x' } }),
    )
    expect(lastReportRoute('book-1')).toBe('/reports/net-worth?period=last_12_months')
  })

  it('/reports redirects to the last report', async () => {
    rememberReport('book-1', 'income-and-spending', {
      period: { kind: 'last_year' },
      side: 'spending',
      category: null,
    })
    const { router } = await mountShell({ path: '/reports', handlers: reportHandlers() })
    await settle()
    expect(router.currentRoute.value.fullPath).toBe('/reports/income-and-spending?period=last_year')
  })

  it('/reports with nothing remembered opens Net worth', async () => {
    const { router } = await mountShell({ path: '/reports', handlers: reportHandlers() })
    await settle()
    expect(router.currentRoute.value.path).toBe('/reports/net-worth')
  })

  it('FEAT-REPORTS-BASIC-AC18: sidebar restores last report and period', async () => {
    const { router } = await mountShell({
      path: '/reports/where-the-money-goes?period=this_year&side=income',
      handlers: reportHandlers(),
    })
    await settle()
    await router.push('/overview')
    await settle()
    const link = document.querySelector<HTMLAnchorElement>('a[href="/reports"]')
    link?.click()
    await settle()
    expect(router.currentRoute.value.path).toBe('/reports/where-the-money-goes')
    expect(router.currentRoute.value.query).toEqual({ period: 'this_year' })
  })
})

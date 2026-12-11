import { cleanup, screen } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { usePrefsStore } from '@/stores/prefs'
import { mountShell, settle, stubLayout } from '@/test/shell'
import { rememberReport } from './state'
import { reportHandlers } from './testing'

async function palette() {
  await userEvent.keyboard('{Control>}k{/Control}')
  await settle()
  const dialog = screen.getByRole('dialog', { name: 'Command palette' })
  return (id: string) => dialog.querySelector(`[data-palette-id="command:${id}"]`)
}

describe('reports commands', () => {
  let restore: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    restore = stubLayout()
  })
  afterEach(() => {
    cleanup()
    restore()
  })

  it('the palette lists the four global commands with the spec labels', async () => {
    await mountShell({ path: '/overview', handlers: reportHandlers() })
    const item = await palette()
    expect(item('reports.netWorth')?.textContent).toContain('Show net worth')
    expect(item('reports.incomeAndSpending')?.textContent).toContain('Show income and spending')
    expect(item('reports.whereTheMoneyGoes')?.textContent).toContain('Show where the money goes')
    expect(item('reports.spendingOverTime')?.textContent).toContain('Show spending over time')
    expect(item('go.reports')?.textContent).toContain('Go to Reports')
    // The view's own command is not listed outside the Reports area.
    expect(item('reports.toggleTable')).toBeNull()
  })

  it('a report command opens that report with the period viewed last', async () => {
    rememberReport('book-1', 'net-worth', {
      period: { kind: 'last_year' },
      side: 'spending',
      category: null,
    })
    const { router } = await mountShell({ path: '/overview', handlers: reportHandlers() })
    const item = await palette()
    item('reports.spendingOverTime')?.dispatchEvent(new MouseEvent('click', { bubbles: true }))
    await settle()
    expect(router.currentRoute.value.fullPath).toBe('/reports/spending-over-time?period=last_year')
  })

  it('G R runs go.reports and opens the last report', async () => {
    rememberReport('book-1', 'income-and-spending', {
      period: { kind: 'this_year' },
      side: 'spending',
      category: null,
    })
    const { router } = await mountShell({ path: '/overview', handlers: reportHandlers() })
    const user = userEvent.setup()
    await user.keyboard('gr')
    await settle()
    expect(router.currentRoute.value.fullPath).toBe('/reports/income-and-spending?period=this_year')
  })

  it('reports.toggleTable flips the view and its label follows', async () => {
    await mountShell({ path: '/reports/net-worth', handlers: reportHandlers() })
    const prefs = usePrefsStore()
    expect(prefs.prefs.reportView).toBe('chart')
    let item = await palette()
    expect(item('reports.toggleTable')?.textContent).toContain('Show as table')
    item('reports.toggleTable')?.dispatchEvent(new MouseEvent('click', { bubbles: true }))
    await settle()
    expect(prefs.prefs.reportView).toBe('table')
    item = await palette()
    expect(item('reports.toggleTable')?.textContent).toContain('Show as chart')
  })
})

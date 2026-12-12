import { cleanup, screen } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it } from 'vitest'
import { mountShell, settle, stubLayout } from '@/test/shell'
import { agg, reportHandlers, whereMoneyGoesReady } from './testing'

describe('ReportTable expandable rows', () => {
  afterEach(cleanup)

  const level = (category: string | null) =>
    whereMoneyGoesReady([], {
      category,
      rows: [
        { account: 'food', depth: 0, directly: false, total: agg('5.00'), share: null },
        { account: 'groceries', depth: 1, directly: false, total: agg('3.00'), share: null },
      ],
    })

  it('the expand button is named "Show sub-categories of {name}" and its icon is hidden', async () => {
    const restore = stubLayout()
    localStorage.clear()
    await mountShell({
      path: '/reports/where-the-money-goes?period=this_year',
      handlers: reportHandlers({ report_where_the_money_goes: () => level(null) }),
    })
    await userEvent.setup().click(screen.getByRole('radio', { name: 'Table' }))
    await settle()
    const button = screen.getByRole('button', { name: 'Show sub-categories of Food' })
    expect(button.querySelector('svg')?.getAttribute('aria-hidden')).toBe('true')
    expect(button.getAttribute('aria-label')).not.toBe('Food')
    restore()
  })

  it('expansion resets when the rows change identity', async () => {
    const restore = stubLayout()
    localStorage.clear()
    const { router } = await mountShell({
      path: '/reports/where-the-money-goes?period=this_year',
      handlers: reportHandlers({
        report_where_the_money_goes: (r) =>
          r.category === null
            ? level(null)
            : whereMoneyGoesReady([], {
                category: r.category,
                rows: [
                  { account: 'food', depth: 0, directly: false, total: agg('5.00'), share: null },
                  { account: 'cash', depth: 1, directly: false, total: agg('3.00'), share: null },
                ],
              }),
      }),
    })
    const user = userEvent.setup()
    await user.click(screen.getByRole('radio', { name: 'Table' }))
    await settle()
    const toggle = () => screen.getByRole('button', { name: 'Show sub-categories of Food' })
    await user.click(toggle())
    expect(toggle().getAttribute('aria-expanded')).toBe('true')
    await router.push('/reports/where-the-money-goes?period=this_year&category=food')
    await settle()
    expect(toggle().getAttribute('aria-expanded')).toBe('false')
    restore()
  })
})

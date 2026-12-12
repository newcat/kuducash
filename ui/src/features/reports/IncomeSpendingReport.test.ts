import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import type { IncomeSpendingResultDto } from '@/api/generated/types'
import { announcement } from '@/shell/announce'
import { mountShell, settle, stubLayout } from '@/test/shell'
import { expectNoForbiddenTerm } from '@/test/terms'
import { agg, flowBucket, incomeSpendingReady, reportHandlers } from './testing'

const PATH = '/reports/income-and-spending?period=custom&from=2026-10&to=2026-11'

/** AC4's book: October is quiet, November has €3,000.00 in and €1,330.00 out. */
const ac4 = (): IncomeSpendingResultDto =>
  incomeSpendingReady(
    [
      flowBucket('2026-10', agg('2000.00'), agg('1500.00'), agg('500.00')),
      flowBucket('2026-11', agg('3000.00'), agg('1330.00'), agg('1670.00')),
    ],
    {
      income: agg('5000.00'),
      spending: agg('2830.00'),
      difference: agg('2170.00'),
      statement: [
        { account: 'salary', depth: 0, total: agg('5000.00') },
        { account: 'food', depth: 0, total: agg('1000.00') },
        { account: 'groceries', depth: 1, total: agg('400.00') },
      ],
    },
  )

async function open(result: () => IncomeSpendingResultDto = ac4, path = PATH) {
  return mountShell({
    path,
    handlers: reportHandlers({ report_income_and_spending: result }),
  })
}
const chart = () => screen.getByRole('group', { name: /^Income and spending, / })
const tip = () => document.querySelector('[data-testid="column-tip"]')?.textContent ?? ''

describe('IncomeSpendingReport', () => {
  let restore: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    restore = stubLayout()
  })
  afterEach(() => {
    cleanup()
    restore()
  })

  it('FEAT-REPORTS-BASIC-AC4: Nov bars and tooltip "Saved €1,670.00"', async () => {
    await open()
    expect(chart().getAttribute('aria-label')).toBe('Income and spending, Oct 2026 to Nov 2026')
    // Two bars per bucket, income in chart-3 and spending in chart-2.
    const bars = [...document.querySelectorAll('.o-column__bar--click')]
    expect(bars.map((b) => b.getAttribute('fill'))).toEqual([
      'var(--o-color-chart-3)',
      'var(--o-color-chart-2)',
      'var(--o-color-chart-3)',
      'var(--o-color-chart-2)',
    ])
    chart().focus()
    const user = userEvent.setup()
    await user.keyboard('{End}')
    await settle()
    expect(announcement.value).toContain('Nov 2026: ')
    expect(announcement.value).toContain('Income: €3,000.00')
    expect(announcement.value).toContain('Spending: €1,330.00')
    expect(announcement.value).toContain('Saved €1,670.00')
    expect(tip()).toContain('Saved €1,670.00')
    expect(tip()).toContain('Spending: €1,330.00')
  })

  it('FEAT-REPORTS-BASIC-AC5: clicking the Nov spending bar opens Search for 1–30 Nov without filters', async () => {
    const { router } = await open()
    const user = userEvent.setup()
    await user.click(document.querySelectorAll('.o-column__bar--click')[3] as Element)
    await settle()
    const route = router.currentRoute.value
    expect(route.path).toBe('/search')
    expect(route.query.period).toBe('custom')
    expect(route.query.from).toBe('2026-11-01')
    expect(route.query.to).toBe('2026-11-30')
    expect(route.query.account).toBeUndefined()
    expect(route.query.q).toBeUndefined()
  })

  it('FEAT-REPORTS-BASIC-AC5: Enter on a bucket opens Search for its dates', async () => {
    const { router } = await open()
    chart().focus()
    await settle()
    const user = userEvent.setup()
    await user.keyboard('{Enter}')
    await settle()
    expect(router.currentRoute.value.path).toBe('/search')
    expect(router.currentRoute.value.query.from).toBe('2026-10-01')
  })

  it('FEAT-REPORTS-BASIC-AC6: headline "Spent €1,020.00 more than you earned" and no danger colour', async () => {
    await open(() =>
      incomeSpendingReady([flowBucket('2026-11', agg('300.00'), agg('1320.00'), agg('-1020.00'))], {
        income: agg('300.00'),
        spending: agg('1320.00'),
        difference: agg('-1020.00'),
      }),
    )
    const headline = document.querySelector('.income-spending__headline')?.textContent ?? ''
    expect(headline).toContain('Income €300.00')
    expect(headline).toContain('Spending €1,320.00')
    expect(headline).toContain('Spent €1,020.00 more than you earned')
    expect(headline).not.toContain('-')
    chart().focus()
    await settle()
    expect(tip()).toContain('Spent €1,020.00 more')
    const user = userEvent.setup()
    await user.click(screen.getByRole('radio', { name: 'Table' }))
    await settle()
    for (const el of document.querySelectorAll('*')) {
      expect(el.getAttribute('class') ?? '').not.toMatch(/danger/)
      expect(el.getAttribute('style') ?? '').not.toContain('--o-color-danger')
    }
  })

  it('FEAT-REPORTS-BASIC-AC13: table with total row and the income statement', async () => {
    await open()
    const user = userEvent.setup()
    await user.click(screen.getByRole('radio', { name: 'Table' }))
    await settle()
    const [buckets, statement] = screen.getAllByRole('table') as [HTMLElement, HTMLElement]
    expect(
      within(buckets)
        .getAllByRole('columnheader')
        .map((h) => h.textContent.trim()),
    ).toEqual(['Period', 'Income', 'Spending', 'Difference'])
    const rowHeaders = (t: HTMLElement) =>
      within(t)
        .getAllByRole('rowheader')
        .map((h) => h.textContent.trim())
    expect(rowHeaders(buckets)).toEqual(['Nov 2026', 'Oct 2026', 'Total'])
    const total = within(buckets).getAllByRole('row')[3] as HTMLElement
    expect(total.textContent).toContain('€5,000.00')
    expect(total.textContent).toContain('€2,830.00')
    expect(total.textContent).toContain('€2,170.00')
    expect(within(statement).getAllByText('Income statement for Oct 2026–Nov 2026')).toHaveLength(2)
    expect(rowHeaders(statement)).toEqual(['Income', 'Salary', 'Spending', 'Food', 'Groceries'])
    const rows = within(statement).getAllByRole('row')
    expect(rows.map((r) => r.getAttribute('aria-level'))).toEqual([
      null,
      null,
      '1',
      '2',
      '1',
      '2',
      '3',
    ])
    expect(rows[2]?.textContent).toContain('€5,000.00')
    expect(rows[6]?.textContent).toContain('€400.00')
  })

  it('FEAT-REPORTS-BASIC-AC2: an incomplete bar gets the icon, a stale value only the tooltip', async () => {
    const missing = agg('100.00', 'missing', { unconverted: [{ amount: '10', commodity: 'x' }] })
    const stale = agg('50.00', 'stale', {
      prices_used: [{ id: 'p1', date: '2026-11-20', inverse: false }],
    })
    await open(() =>
      incomeSpendingReady(
        [
          flowBucket('2026-10', missing, agg('10.00'), agg('90.00')),
          flowBucket('2026-11', agg('10.00'), stale, agg('-40.00')),
        ],
        { income: agg('110.00'), spending: agg('60.00'), difference: agg('50.00') },
      ),
    )
    expect(document.querySelectorAll('.o-column__warn')).toHaveLength(1)
    chart().focus()
    const user = userEvent.setup()
    await user.keyboard('{End}')
    await settle()
    expect(document.querySelectorAll('.o-column__tip-icon')).toHaveLength(1)
    expect(tip()).toContain('The price is from Nov 20, 2026.')
  })

  it('FEAT-REPORTS-BASIC-AC18: plain mode has no forbidden term in chart or table', async () => {
    await open()
    expectNoForbiddenTerm(document.body.textContent)
    const user = userEvent.setup()
    await user.click(screen.getByRole('radio', { name: 'Table' }))
    await settle()
    expectNoForbiddenTerm(document.body.textContent)
  })
})

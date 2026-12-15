import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import type { AccountDto, SpendingOverTimeResultDto } from '@/api/generated/types'
import { announcement } from '@/shell/announce'
import { ACCOUNTS, mountShell, settle, stubLayout } from '@/test/shell'
import { expectNoForbiddenTerm } from '@/test/terms'
import { agg, reportHandlers, seriesRow, spendingOverTimeReady } from './testing'

const PATH = '/reports/spending-over-time?period=custom&from=2026-10&to=2026-11'

const cat = (id: string, name: string): AccountDto => ({
  ...(ACCOUNTS.find((a) => a.id === 'groceries') as AccountDto),
  id,
  name,
  parent: null,
})
const LONG = Array.from({ length: 7 }, (_, i) => `Category with a rather long name ${String(i)}`)
const accounts = [
  ...ACCOUNTS,
  cat('rent', 'Rent'),
  cat('fun', 'Fun'),
  cat('misc', 'Misc'),
  ...LONG.map((n, i) => cat(`c${String(i)}`, n)),
]

/** October and November: Rent is the largest in both, Fun has more refunds than spending in Nov. */
const book = (): SpendingOverTimeResultDto =>
  spendingOverTimeReady(
    ['2026-10', '2026-11'],
    [
      seriesRow('rent', 1, [agg('300.00'), agg('400.00')], agg('700.00')),
      seriesRow('food', 2, [agg('200.00'), agg('100.00')], agg('300.00')),
      seriesRow('fun', 3, [agg('50.00'), agg('-30.00')], agg('20.00')),
      seriesRow(null, 8, [agg('10.00'), agg('20.00')], agg('30.00')),
    ],
    {
      folded: [seriesRow('misc', 8, [agg('4.00'), agg('6.00')], agg('10.00'))],
      columnTotals: [agg('560.00'), agg('490.00')],
      total: agg('1050.00'),
    },
  )

async function open(result: () => SpendingOverTimeResultDto = book, path = PATH) {
  return mountShell({
    path,
    handlers: reportHandlers({
      list_accounts: (r) => ({
        total: accounts.length,
        offset: r.offset,
        rows: accounts.slice(r.offset, r.offset + r.limit),
      }),
      report_spending_over_time: result,
    }),
  })
}
const chart = () => screen.getByRole('group', { name: /^Spending over time, / })
const tip = () => document.querySelector('[data-testid="column-tip"]')?.textContent ?? ''
const segments = () =>
  [...document.querySelectorAll('rect.k-chart__mark')].filter(
    (e) => !e.classList.contains('k-chart__pattern'),
  )

describe('SpendingOverTimeReport', () => {
  let restore: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    restore = stubLayout()
  })
  afterEach(() => {
    cleanup()
    restore()
  })

  it('FEAT-REPORTS-BASIC-AC10: colours 1–7 follow the series, Other uses colour 8 in every column', async () => {
    await open()
    expect(segments().map((s) => s.getAttribute('fill'))).toEqual(
      ['1', '2', '3', '8', '1', '2', '3', '8'].map((n) => `var(--k-color-chart-${n})`),
    )
    // The legend names the categories in stacking order, Other included.
    const legend = [...document.querySelectorAll('.k-chart__legend-item')].map((e) =>
      e.textContent.trim(),
    )
    expect(legend).toEqual(['Rent', 'Food', 'Fun', 'Other'])
  })

  it('FEAT-REPORTS-BASIC-AC9: negative month adds nothing to the stack and the tooltip says "more refunds than spending"', async () => {
    await open()
    // Fun in November is the 7th segment.
    expect(segments()[6]?.getAttribute('height')).toBe('0')
    // A pixel height, not an amount.
    // eslint-disable-next-line no-restricted-syntax
    expect(Number(segments()[2]?.getAttribute('height'))).toBeGreaterThan(0)
    chart().focus()
    const user = userEvent.setup()
    await user.keyboard('{End}')
    await settle()
    expect(tip()).toContain('Fun: −€30.00 (more refunds than spending)')
    // Largest first, then the column total.
    const order = [
      'Rent: €400.00',
      'Food: €100.00',
      'Other: €20.00',
      'Fun: −€30.00',
      'Total: €490.00',
    ]
    const at = order.map((o) => tip().indexOf(o))
    expect(at.every((i) => i >= 0)).toBe(true)
    expect(at).toEqual([...at].sort((a, b) => a - b))
    expect(tip()).toContain('Nov 2026')
  })

  it('FEAT-REPORTS-BASIC-AC9: a negative folded category is named in the tooltip of Other, which stacks the core value', async () => {
    await open(() =>
      spendingOverTimeReady(
        ['2026-10', '2026-11'],
        [
          seriesRow('rent', 1, [agg('300.00'), agg('400.00')], agg('700.00')),
          seriesRow(null, 8, [agg('50.00'), agg('20.00')], agg('70.00'), [
            agg('50.00'),
            agg('50.00'),
          ]),
        ],
        {
          folded: [
            seriesRow('misc', 8, [agg('50.00'), agg('50.00')], agg('100.00')),
            seriesRow('fun', 8, [agg('0.00'), agg('-30.00')], agg('-30.00')),
          ],
          columnTotals: [agg('350.00'), agg('420.00')],
          total: agg('770.00'),
        },
      ),
    )
    chart().focus()
    const user = userEvent.setup()
    await user.keyboard('{End}')
    await settle()
    expect(tip()).toContain('Other: €50.00')
    expect(tip()).toContain('Fun: −€30.00 (more refunds than spending)')
    // The segment is drawn from the stack (50), not the cell (20): taller than 20 would be.
    const [rent, other] = [segments()[2], segments()[3]]
    // A pixel height, not an amount.
    // eslint-disable-next-line no-restricted-syntax
    const h = (e: Element | undefined) => Number(e?.getAttribute('height'))
    expect(h(other)).toBeGreaterThan(h(rent) / 8 - 0.5)
    expect(h(other) / h(rent)).toBeCloseTo(50 / 400, 1)
  })

  it('FEAT-REPORTS-BASIC-AC10: eight long category names are all in the legend', async () => {
    const rows = LONG.map((n, i) => seriesRow(`c${String(i)}`, i + 1, [agg('10.00')], agg('10.00')))
    await open(
      () =>
        spendingOverTimeReady(
          ['2026-11'],
          [...rows, seriesRow(null, 8, [agg('5.00')], agg('5.00'))],
          { columnTotals: [agg('75.00')], total: agg('75.00') },
        ),
      '/reports/spending-over-time?period=custom&from=2026-11&to=2026-11',
    )
    const legend = [...document.querySelectorAll('.k-chart__legend-item')].map((e) =>
      e.textContent.trim(),
    )
    expect(legend).toHaveLength(8)
    expect(legend.slice(0, 7)).toEqual(LONG)
    expect(legend[7]).toBe('Other')
  })

  it('segment click opens Search with sub-accounts; Other without account', async () => {
    const { router } = await open()
    const user = userEvent.setup()
    await user.click(segments()[5] as Element)
    await settle()
    let q = router.currentRoute.value.query
    expect(router.currentRoute.value.path).toBe('/search')
    expect(q.account).toBe('food')
    expect(q.sub).toBe('1')
    expect(q.from).toBe('2026-11-01')
    expect(q.to).toBe('2026-11-30')
    await router.push('/reports/spending-over-time?period=custom&from=2026-10&to=2026-11')
    await settle()
    await user.click(segments()[7] as Element)
    await settle()
    q = router.currentRoute.value.query
    expect(router.currentRoute.value.path).toBe('/search')
    expect(q.account).toBeUndefined()
    expect(q.from).toBe('2026-11-01')
  })

  it('keyboard: Up selects a segment and announces it; Enter opens Search with sub-accounts', async () => {
    const { router } = await open()
    chart().focus()
    const user = userEvent.setup()
    await user.keyboard('{End}{ArrowUp}')
    await settle()
    expect(announcement.value).toBe('Rent: €400.00')
    expect(document.querySelectorAll('.k-column__focus')).toHaveLength(2)
    await user.keyboard('{ArrowUp}{Enter}')
    await settle()
    const q = router.currentRoute.value.query
    expect(router.currentRoute.value.path).toBe('/search')
    expect(q.account).toBe('food')
    expect(q.sub).toBe('1')
    expect(q.from).toBe('2026-11-01')
  })

  it('keyboard: the Other segment opens the bucket without account; refunds are announced', async () => {
    const { router } = await open()
    chart().focus()
    const user = userEvent.setup()
    await user.keyboard('{End}{ArrowUp}{ArrowUp}{ArrowUp}')
    await settle()
    expect(announcement.value).toBe('Fun: −€30.00 (more refunds than spending)')
    await user.keyboard('{ArrowUp}{Enter}')
    await settle()
    const q = router.currentRoute.value.query
    expect(router.currentRoute.value.path).toBe('/search')
    expect(q.account).toBeUndefined()
    expect(q.from).toBe('2026-11-01')
  })

  it('FEAT-REPORTS-BASIC-AC11: 21 yearly columns, last labelled "2026 so far"', async () => {
    const years = () => {
      const r = spendingOverTimeReady(
        Array.from({ length: 21 }, (_, i) => `${String(2006 + i)}-01`),
        [
          seriesRow(
            'food',
            1,
            Array.from({ length: 21 }, () => agg('10.00')),
            agg('210.00'),
          ),
        ],
        { columnTotals: Array.from({ length: 21 }, () => agg('10.00')), total: agg('210.00') },
      )
      if (r.kind === 'ready') {
        r.report.period.kind = 'year'
        r.report.period.buckets = r.report.period.buckets.map((b, i) => ({
          first: `${String(2006 + i)}-01-01`,
          last: `${String(2006 + i)}-12-31`,
          so_far: i === 20,
          whole: i !== 20,
        }))
      }
      return r
    }
    await open(years, '/reports/spending-over-time?period=all_time')
    expect(segments()).toHaveLength(21)
    chart().focus()
    const user = userEvent.setup()
    await user.keyboard('{End}')
    await settle()
    expect(tip()).toContain('2026 so far')
    await user.click(screen.getByRole('radio', { name: 'Table' }))
    await settle()
    const heads = within(screen.getByRole('table'))
      .getAllByRole('columnheader')
      .map((h) => h.textContent.trim())
    expect(heads[1]).toBe('2006')
    expect(heads[21]).toBe('2026 so far')
  })

  it('table: categories by buckets, legend order then the folded ones, row and column totals', async () => {
    await open()
    const user = userEvent.setup()
    await user.click(screen.getByRole('radio', { name: 'Table' }))
    await settle()
    const table = screen.getByRole('table')
    expect(
      within(table)
        .getAllByRole('columnheader')
        .map((h) => h.textContent.trim()),
    ).toEqual(['Category', 'Oct 2026', 'Nov 2026', 'Total'])
    expect(
      within(table)
        .getAllByRole('rowheader')
        .map((h) => h.textContent.trim()),
    ).toEqual(['Rent', 'Food', 'Fun', 'Other', 'Misc', 'Total'])
    const rows = within(table).getAllByRole('row')
    expect(rows[1]?.textContent).toContain('€700.00')
    expect(rows[3]?.textContent).toContain('−€30.00')
    expect(
      within(rows[3] as HTMLElement).getByRole('img', { name: 'more refunds than spending' }),
    ).toBeTruthy()
    expect(rows[5]?.textContent).toContain('€10.00')
    expect(rows[6]?.textContent).toContain('€560.00')
    expect(rows[6]?.textContent).toContain('€490.00')
    expect(rows[6]?.textContent).toContain('€1,050.00')
    expectNoForbiddenTerm(document.body.textContent)
  })
})

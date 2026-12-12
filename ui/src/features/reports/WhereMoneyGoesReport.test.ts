import Decimal from 'decimal.js'
import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import type {
  AccountDto,
  BarDto,
  LevelRowDto,
  WhereMoneyGoesRequest,
  WhereMoneyGoesResultDto,
} from '@/api/generated/types'
import { mountShell, settle, stubLayout, ACCOUNTS } from '@/test/shell'
import { expectNoForbiddenTerm } from '@/test/terms'
import { agg, reportHandlers, whereMoneyGoesReady } from './testing'

const PATH = '/reports/where-the-money-goes?period=this_year'

const cat = (id: string, name: string, extra: Partial<AccountDto> = {}): AccountDto => ({
  ...(ACCOUNTS.find((a) => a.id === 'groceries') as AccountDto),
  id,
  name,
  parent: null,
  ...extra,
})
const TOP = Array.from({ length: 14 }, (_, i) =>
  cat(`cat${String(i + 1)}`, `Category ${String(i + 1)}`),
)
const accounts = [...ACCOUNTS, ...TOP, cat('restaurants', 'Restaurants', { parent: 'food' })]

const bar = (id: string, amount: string, pct: number | null, children = false): BarDto => ({
  kind: { kind: 'category', has_children: children },
  account: id,
  total: agg(amount),
  share: pct === null ? null : { kind: 'percent', value: String(pct) },
})

/** AC7's book: 14 categories, the largest 10 get a bar and the last 4 are folded into Other. */
const ac7 = (): WhereMoneyGoesResultDto =>
  whereMoneyGoesReady(
    [
      ...TOP.slice(0, 10).map((c, i) => bar(c.id, `${String(1000 - i * 10)}.00`, 9)),
      {
        kind: { kind: 'other', count: 4 },
        account: null,
        total: agg('610.20'),
        share: { kind: 'below_one', negative: false },
      },
    ],
    {
      total: agg('10000.00'),
      rows: TOP.map((c, i): LevelRowDto => ({
        account: c.id,
        depth: 0,
        directly: false,
        total: agg(`${String(1000 - i * 10)}.00`),
        share: { kind: 'percent', value: '7' },
      })),
    },
  )

/** AC8's book: Food €500.00 at the top, then its level: Groceries, Restaurants, directly. */
const food = (category: string | null): WhereMoneyGoesResultDto =>
  category === null
    ? whereMoneyGoesReady([bar('food', '500.00', 100, true)], { total: agg('500.00') })
    : whereMoneyGoesReady(
        [
          bar('groceries', '300.00', 60),
          bar('restaurants', '150.00', 30),
          {
            kind: { kind: 'directly' },
            account: 'food',
            total: agg('50.00'),
            share: { kind: 'percent', value: '10' },
          },
        ],
        { category: 'food', path: ['food'], total: agg('500.00') },
      )

type Handler = (r: WhereMoneyGoesRequest) => WhereMoneyGoesResultDto

async function open(result: Handler, path = PATH) {
  return mountShell({
    path,
    handlers: reportHandlers({
      list_accounts: (r) => ({
        total: accounts.length,
        offset: r.offset,
        rows: accounts.slice(r.offset, r.offset + r.limit),
      }),
      report_where_the_money_goes: result,
    }),
  })
}
const chart = () => screen.getByRole('group', { name: /^Spending by category/ })
const bars = () =>
  [...document.querySelectorAll('.o-ranked__bar--click, .o-ranked__bar')].filter(
    (e) => !e.classList.contains('o-chart__pattern'),
  )
/** Each row's texts (name, then value), joined with a space. */
const rowTexts = () =>
  [...document.querySelectorAll('.o-ranked__row')].map((r) =>
    [...r.querySelectorAll('text')].map((t) => t.textContent.trim()).join(' '),
  )

describe('WhereMoneyGoesReport', () => {
  let restore: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    restore = stubLayout()
  })
  afterEach(() => {
    cleanup()
    restore()
  })

  it('FEAT-REPORTS-BASIC-AC7: ten bars, then "Other (4 categories)", table lists all 14', async () => {
    await open(ac7)
    const rows = rowTexts()
    expect(rows).toHaveLength(11)
    expect(rows[0]).toBe('Category 1 €1,000.00 · 9 %')
    expect(rows[10]).toBe('Other (4 categories) €610.20 · <1 %')
    // One hue; Other in the muted tone.
    const fills = bars().map((b) => b.getAttribute('fill'))
    expect(fills.slice(0, 10).every((f) => f === 'var(--o-color-chart-1)')).toBe(true)
    expect(fills[10]).toBe('var(--o-color-text-muted)')
    // Bars start at a zero baseline: longer amount, longer bar.
    const widths = bars().map((b) => new Decimal(b.getAttribute('width') ?? '0'))
    expect(widths[0]?.gt(widths[9] ?? 0)).toBe(true)
    const user = userEvent.setup()
    await user.click(screen.getByRole('radio', { name: 'Table' }))
    await settle()
    const table = screen.getByRole('table')
    expect(within(table).getAllByRole('row')).toHaveLength(1 + 14 + 1)
    expectNoForbiddenTerm(document.body.textContent)
  })

  it('FEAT-REPORTS-BASIC-AC8: Food drills down, breadcrumb, route has category; Groceries opens Search', async () => {
    const { router } = await open((r) => food(r.category))
    expect(rowTexts()).toEqual(['Food €500.00 · 100 %'])
    const user = userEvent.setup()
    await user.click(bars()[0] as Element)
    await settle()
    expect(router.currentRoute.value.query.category).toBe('food')
    expect(router.currentRoute.value.query.side).toBe('spending')
    expect(rowTexts()).toEqual([
      'Groceries €300.00 · 60 %',
      'Restaurants €150.00 · 30 %',
      'Food (directly) €50.00 · 10 %',
    ])
    expect(
      document.querySelector('.where-money__crumbs')?.textContent.replace(/\s+/g, ' ').trim(),
    ).toBe('All categories › Food')
    // Groceries is a leaf: Search for it and the period, without sub-accounts.
    await user.click(bars()[0] as Element)
    await settle()
    const route = router.currentRoute.value
    expect(route.path).toBe('/search')
    expect(route.query.account).toBe('groceries')
    expect(route.query.sub).toBe('0')
    expect(route.query.from).toBe('2026-01-01')
    expect(route.query.to).toBe('2026-12-31')
  })

  it('FEAT-REPORTS-BASIC-AC8: the breadcrumb leads back and the directly bar opens Search', async () => {
    const { router } = await open((r) => food(r.category), `${PATH}&category=food`)
    const user = userEvent.setup()
    await user.keyboard('{Tab}')
    chart().focus()
    await user.keyboard('{End}{Enter}')
    await settle()
    expect(router.currentRoute.value.path).toBe('/search')
    expect(router.currentRoute.value.query.account).toBe('food')
    expect(router.currentRoute.value.query.sub).toBe('0')
    await router.push(`${PATH}&category=food`)
    await settle()
    await user.click(screen.getByRole('link', { name: 'All categories' }))
    await settle()
    expect(router.currentRoute.value.query.category).toBeUndefined()
    expect(router.currentRoute.value.query.side).toBe('spending')
  })

  it('FEAT-REPORTS-BASIC-AC9: negative category only in the table with −€30.00', async () => {
    await open(() =>
      whereMoneyGoesReady([bar('food', '500.00', 100)], {
        total: agg('470.00'),
        rows: [
          {
            account: 'food',
            depth: 0,
            directly: false,
            total: agg('500.00'),
            share: { kind: 'percent', value: '106' },
          },
          {
            account: 'cat1',
            depth: 0,
            directly: false,
            total: agg('-30.00'),
            share: { kind: 'below_one', negative: true },
          },
        ],
      }),
    )
    expect(rowTexts().join('|')).not.toContain('30.00')
    const user = userEvent.setup()
    await user.click(screen.getByRole('radio', { name: 'Table' }))
    await settle()
    const row = screen.getByRole('row', { name: /Category 1/ })
    expect(row.textContent).toContain('−€30.00')
    expect(row.textContent).toContain('−<1 %')
  })

  it('FEAT-REPORTS-BASIC 6.7: sub-category rows are collapsed and expand with the keyboard', async () => {
    await open(() =>
      whereMoneyGoesReady([bar('food', '500.00', 100, true)], {
        total: agg('500.00'),
        rows: [
          {
            account: 'food',
            depth: 0,
            directly: false,
            total: agg('500.00'),
            share: { kind: 'percent', value: '100' },
          },
          {
            account: 'groceries',
            depth: 1,
            directly: false,
            total: agg('300.00'),
            share: { kind: 'percent', value: '60' },
          },
        ],
      }),
    )
    const user = userEvent.setup()
    await user.click(screen.getByRole('radio', { name: 'Table' }))
    await settle()
    expect(screen.queryByRole('row', { name: /Groceries/ })).toBeNull()
    const toggle = screen.getByRole('button', { name: 'Show sub-categories of Food' })
    expect(toggle.getAttribute('aria-expanded')).toBe('false')
    toggle.focus()
    await user.keyboard('{Enter}')
    await settle()
    expect(toggle.getAttribute('aria-expanded')).toBe('true')
    expect(screen.getByRole('row', { name: /Groceries/ }).textContent).toContain('€300.00')
    await user.keyboard(' ')
    await settle()
    expect(toggle.getAttribute('aria-expanded')).toBe('false')
    expect(screen.queryByRole('row', { name: /Groceries/ })).toBeNull()
  })

  it('shows "—" in the table when the level has no share', async () => {
    await open(() =>
      whereMoneyGoesReady([], {
        rows: [{ account: 'food', depth: 0, directly: false, total: agg('-5.00'), share: null }],
        total: agg('-5.00'),
      }),
    )
    const user = userEvent.setup()
    await user.click(screen.getByRole('radio', { name: 'Table' }))
    await settle()
    expect(screen.getByRole('row', { name: /Food/ }).textContent).toContain('—')
  })

  it('an incomplete bar gets the warning icon; Other cannot be activated', async () => {
    const { router } = await open(() =>
      whereMoneyGoesReady(
        [
          {
            ...bar('food', '500.00', 90),
            total: agg('500.00', 'missing', { unconverted: [{ amount: '3', commodity: 'c-eur' }] }),
          },
          {
            kind: { kind: 'other', count: 2 },
            account: null,
            total: agg('50.00'),
            share: { kind: 'percent', value: '10' },
          },
        ],
        { total: agg('550.00') },
      ),
    )
    expect(document.querySelectorAll('.o-chart__warn')).toHaveLength(1)
    const user = userEvent.setup()
    await user.click(document.querySelectorAll('.o-ranked__bar')[1] as Element)
    await settle()
    expect(router.currentRoute.value.path).toBe('/reports/where-the-money-goes')
  })

  it('income switch changes the route side', async () => {
    const { router } = await open(
      (r) => whereMoneyGoesReady([], { side: r.side }),
      `${PATH}&category=food`,
    )
    const user = userEvent.setup()
    await user.click(screen.getByRole('radio', { name: 'Income' }))
    await settle()
    expect(router.currentRoute.value.query.side).toBe('income')
    expect(router.currentRoute.value.query.category).toBeUndefined()
    expect(router.currentRoute.value.query.period).toBe('this_year')
  })
})

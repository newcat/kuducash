// @vitest-environment node
import { describe, expect, it } from 'vitest'
import { createKuduCashI18n } from '@/i18n'
import type { AggregateValuationDto } from '@/api/generated/types'
import { outcomeText } from '@/features/reports/present'
import {
  addDays,
  barPercents,
  comingUpUrl,
  currentMonth,
  incomeSpendingLink,
  missingPricesText,
  netWorthLink,
  stalePricesText,
  topSpendingLink,
} from './present'
import { searchQuery } from '@/features/search/url'

const t = (key: string, params?: Record<string, string>, plural?: number) => {
  const i18n = createKuduCashI18n('en')
  return plural === undefined
    ? i18n.global.t(key, params ?? {})
    : i18n.global.t(key, params ?? {}, plural)
}

describe('missingPricesText', () => {
  it('FEAT-OVERVIEW-AC4: one missing price names the symbol', () => {
    expect(missingPricesText(['VWCE'], t, 'en')).toBe(
      'No price for VWCE, so your net worth is incomplete.',
    )
  })

  it('FEAT-OVERVIEW-AC4: two missing prices are listed', () => {
    expect(missingPricesText(['VWCE', 'ACME'], t, 'en')).toBe(
      'No prices for VWCE and ACME, so your net worth is incomplete.',
    )
  })

  it('FEAT-OVERVIEW-AC4: five missing prices show three names and the rest as a count', () => {
    expect(missingPricesText(['A', 'B', 'C', 'D', 'E'], t, 'en')).toBe(
      'No prices for A, B, C and 2 more, so your net worth is incomplete.',
    )
  })
})

describe('stalePricesText', () => {
  it('FEAT-OVERVIEW-AC5: two stale prices with their ages', () => {
    expect(
      stalePricesText(
        [
          { symbol: 'VWCE', days: 38 },
          { symbol: 'USD', days: 5 },
        ],
        t,
      ),
    ).toBe('2 prices are out of date: VWCE (38 days), USD (5 days).')
  })

  it('FEAT-OVERVIEW-AC5: one stale price is singular', () => {
    expect(stalePricesText([{ symbol: 'VWCE', days: 1 }], t)).toBe(
      '1 price is out of date: VWCE (1 day).',
    )
  })

  it('FEAT-OVERVIEW-AC5: five stale prices show three, then the rest as a count', () => {
    const items = ['A', 'B', 'C', 'D', 'E'].map((symbol) => ({ symbol, days: 9 }))
    expect(stalePricesText(items, t)).toBe(
      '5 prices are out of date: A (9 days), B (9 days), C (9 days) and 2 more.',
    )
  })
})

describe('barPercents', () => {
  it('FEAT-OVERVIEW-AC3: bar percents relative to the largest', () => {
    const p = barPercents(['950.00', '412.80', '120.00'])
    expect(p[0]).toBe(100)
    expect(p[1]).toBeCloseTo(43.45, 2)
    expect(p[2]).toBeCloseTo(12.63, 2)
  })

  it('FEAT-OVERVIEW-AC3: no bars, or only zero, give no width', () => {
    expect(barPercents([])).toEqual([])
    expect(barPercents(['0.00'])).toEqual([0])
  })
})

describe('links', () => {
  it('FEAT-OVERVIEW-AC3: top spending link is Where the money goes, spending, Dec 2026', () => {
    expect(currentMonth('2026-12-09')).toBe('2026-12')
    expect(topSpendingLink('2026-12-09', 'this_month')).toEqual({
      path: '/reports/where-the-money-goes',
      query: { period: 'custom', from: '2026-12', to: '2026-12', side: 'spending' },
    })
  })

  it('FEAT-OVERVIEW-AC16: top spending link of the year is Where the money goes, spending, This year', () => {
    expect(topSpendingLink('2026-12-09', 'this_year')).toEqual({
      path: '/reports/where-the-money-goes',
      query: { period: 'this_year', side: 'spending' },
    })
  })

  it('FEAT-OVERVIEW-AC18: top spending link carries the category when drilled into', () => {
    expect(topSpendingLink('2026-12-09', 'this_month', 'abc')).toEqual({
      path: '/reports/where-the-money-goes',
      query: {
        period: 'custom',
        from: '2026-12',
        to: '2026-12',
        side: 'spending',
        category: 'abc',
      },
    })
    expect(topSpendingLink('2026-12-09', 'this_month', null)).toEqual(
      topSpendingLink('2026-12-09', 'this_month'),
    )
  })

  it('FEAT-OVERVIEW-AC1: net worth and income links open with Last 12 months', () => {
    expect(netWorthLink).toEqual({
      path: '/reports/net-worth',
      query: { period: 'last_12_months' },
    })
    expect(incomeSpendingLink).toEqual({
      path: '/reports/income-and-spending',
      query: { period: 'last_12_months' },
    })
  })

  it('FEAT-OVERVIEW-AC7: coming up url is custom 2026-12-10..2026-12-16', () => {
    const u = comingUpUrl('2026-12-09')
    expect(u.period).toBe('custom')
    expect(u.from).toBe('2026-12-10')
    expect(u.to).toBe('2026-12-16')
    expect(searchQuery(u)).toEqual({ period: 'custom', from: '2026-12-10', to: '2026-12-16' })
  })

  it('FEAT-OVERVIEW-AC7: addDays crosses month and year ends', () => {
    expect(addDays('2026-12-30', 2)).toBe('2027-01-01')
    expect(addDays('2026-01-31', 1)).toBe('2026-02-01')
    expect(addDays('2024-02-28', 1)).toBe('2024-02-29')
    expect(addDays('2026-03-01', -1)).toBe('2026-02-28')
  })
})

describe('outcomeText', () => {
  const v = (amount: string): AggregateValuationDto => ({
    status: 'exact',
    known: { amount, commodity: 'c-eur' },
    unconverted: [],
    prices_used: [],
  })
  const money = (a: string) => `€${a}`
  it('FEAT-OVERVIEW-AC2: saved and spent wording drops the sign', () => {
    expect(outcomeText(v('620.10'), 'saved', money, t)).toBe('Saved €620.10')
    expect(outcomeText(v('-80.00'), 'spent_short', money, t)).toBe('Spent €80.00 more')
    expect(outcomeText(v('-80.00'), 'spent_long', money, t)).toBe(
      'Spent €80.00 more than you earned',
    )
  })
})

import Decimal from 'decimal.js'
import type { RouteLocationRaw } from 'vue-router'
import type { DateText, DecimalText, MonthText, OverviewPeriodDto } from '@/api/generated/types'
import type { Translate } from '@/i18n/context'
import { reportQuery, DEFAULT_REPORT_URL } from '@/features/reports/url'
import { DEFAULT_SEARCH_URL, type SearchUrl } from '@/features/search/url'

/** How many names a list shows before "and {count} more" (FEAT-OVERVIEW 3.1). */
const LIST_NAMES = 3
/** Coming up looks this many days past today (FEAT-OVERVIEW 3.4). */
const COMING_UP_DAYS = 7

/** A calendar date `n` days later (or earlier): UTC arithmetic, so no time zone shifts it. */
export function addDays(d: DateText, n: number): DateText {
  const [y, m, day] = d.split('-').map(Number) as [number, number, number]
  const at = new Date(0)
  at.setUTCFullYear(y, m - 1, day + n) // Date.UTC would read years below 100 as 19xx
  const p = (v: number) => String(v).padStart(2, '0')
  return `${String(at.getUTCFullYear()).padStart(4, '0')}-${p(at.getUTCMonth() + 1)}-${p(at.getUTCDate())}`
}

/** The month `today` is in. */
export function currentMonth(today: DateText): MonthText {
  return today.slice(0, 7)
}

const lastTwelveMonths = { ...DEFAULT_REPORT_URL, period: { kind: 'last_12_months' } as const }

/** Net worth with Last 12 months (FEAT-OVERVIEW 2.1). */
export const netWorthLink: RouteLocationRaw = {
  path: '/reports/net-worth',
  query: reportQuery(lastTwelveMonths, 'net-worth'),
}

/** Income and spending with Last 12 months. */
export const incomeSpendingLink: RouteLocationRaw = {
  path: '/reports/income-and-spending',
  query: reportQuery(lastTwelveMonths, 'income-and-spending'),
}

/** Where the money goes, Spending, for the current month alone, or This year. */
export function topSpendingLink(today: DateText, period: OverviewPeriodDto): RouteLocationRaw {
  if (period === 'this_year') {
    return {
      path: '/reports/where-the-money-goes',
      query: reportQuery(
        { period: { kind: 'this_year' }, side: 'spending', category: null },
        'where-the-money-goes',
      ),
    }
  }
  const month = currentMonth(today)
  return {
    path: '/reports/where-the-money-goes',
    query: reportQuery(
      { period: { kind: 'custom', from: month, to: month }, side: 'spending', category: null },
      'where-the-money-goes',
    ),
  }
}

/** Search for tomorrow through today + 7, the window of Coming up. */
export function comingUpUrl(today: DateText): SearchUrl {
  return {
    ...DEFAULT_SEARCH_URL,
    period: 'custom',
    from: addDays(today, 1),
    to: addDays(today, COMING_UP_DAYS),
  }
}

/** "A, B, C and 2 more" for the names beyond the first three. */
function withMore(names: string[], t: Translate): string {
  const shown = names.slice(0, LIST_NAMES).join(', ')
  const rest = names.length - LIST_NAMES
  return rest > 0 ? `${shown} ${t('overview.attention.more', { count: String(rest) })}` : shown
}

/** The Needs attention line for held securities and currencies without a price. */
export function missingPricesText(symbols: string[], t: Translate, locale: string): string {
  if (symbols.length === 1) {
    return t('overview.attention.missing', { symbol: symbols[0] as string }, 1)
  }
  const list =
    symbols.length <= LIST_NAMES
      ? new Intl.ListFormat(locale, { type: 'conjunction' }).format(symbols)
      : withMore(symbols, t)
  return t('overview.attention.missing', { list }, symbols.length)
}

/** The Needs attention line for out-of-date prices, with their ages. */
export function stalePricesText(items: { symbol: string; days: number }[], t: Translate): string {
  const named = items.map((i) =>
    t('overview.attention.stale_item', { symbol: i.symbol, count: String(i.days) }, i.days),
  )
  return t(
    'overview.attention.stale',
    { count: String(items.length), list: withMore(named, t) },
    items.length,
  )
}

/** Each bar's width as a percentage of the largest total (the only `toNumber`, decision 11). */
export function barPercents(totals: DecimalText[]): number[] {
  const largest = totals.reduce((max, v) => Decimal.max(max, new Decimal(v)), new Decimal(0))
  if (largest.isZero()) return totals.map(() => 0)
  return totals.map((v) => new Decimal(v).div(largest).mul(100).toNumber())
}

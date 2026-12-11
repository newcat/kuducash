import type { LocationQuery } from 'vue-router'
import type { DateText, RowStatusDto, SearchSortKeyDto } from '@/api/generated/types'
import type { PeriodChoice } from '@/stores/register-filters'

/**
 * What the search route holds (FEAT-SEARCH 2.1): the period, the account filter, the status, the
 * sort order and Close matches. The text and the amount range are not here, because a route never
 * contains descriptions or amounts (UX-APP-SHELL 4.1, FEAT-SEARCH 2.2).
 */
export interface SearchUrl {
  period: PeriodChoice
  /** The dates of a `custom` period. */
  from: DateText | null
  to: DateText | null
  account: string | null
  /** Include sub-accounts; `null` is the default for the account (on when it has children). */
  sub: boolean | null
  status: RowStatusDto | null
  sort: SearchSortKeyDto
  dir: 'asc' | 'desc'
  close: boolean
}

export const DEFAULT_SEARCH_URL: Readonly<SearchUrl> = Object.freeze({
  period: 'all',
  from: null,
  to: null,
  account: null,
  sub: null,
  status: null,
  sort: 'date',
  dir: 'desc',
  close: false,
})

const PERIODS: readonly PeriodChoice[] = [
  'all',
  'this_month',
  'last_month',
  'this_year',
  'last_year',
  'this_fiscal_year',
  'last_fiscal_year',
  'custom',
]
const STATUSES: readonly RowStatusDto[] = ['not_reconciled', 'cleared', 'reconciled']
const SORTS: readonly SearchSortKeyDto[] = ['date', 'description', 'amount']
const DATE = /^\d{4}-\d{2}-\d{2}$/

function one(q: LocationQuery, key: string): string | null {
  const v = q[key]
  const first = Array.isArray(v) ? v[0] : v
  return typeof first === 'string' && first !== '' ? first : null
}

/** The criteria of a route's query; anything unreadable falls back to its default. */
export function parseSearchUrl(q: LocationQuery): SearchUrl {
  const period = one(q, 'period')
  const from = one(q, 'from')
  const to = one(q, 'to')
  const status = one(q, 'status')
  const sort = one(q, 'sort')
  const dir = one(q, 'dir')
  const sub = one(q, 'sub')
  const account = one(q, 'account')
  const custom = period === 'custom'
  return {
    period: PERIODS.find((p) => p === period) ?? 'all',
    from: custom && from !== null && DATE.test(from) ? from : null,
    to: custom && to !== null && DATE.test(to) ? to : null,
    account,
    sub: account !== null && (sub === '0' || sub === '1') ? sub === '1' : null,
    // Status applies to an account's splits only (FEAT-SEARCH 3.5).
    status: account !== null ? (STATUSES.find((s) => s === status) ?? null) : null,
    sort: SORTS.find((s) => s === sort) ?? 'date',
    dir: dir === 'asc' || dir === 'desc' ? dir : 'desc',
    close: one(q, 'close') === '1',
  }
}

/** The query of a route for `u`, without what is at its default. Never holds text or amounts. */
export function searchQuery(u: SearchUrl): Record<string, string> {
  const q: Record<string, string> = {}
  if (u.period !== 'all') q['period'] = u.period
  if (u.period === 'custom') {
    if (u.from !== null) q['from'] = u.from
    if (u.to !== null) q['to'] = u.to
  }
  if (u.account !== null) {
    q['account'] = u.account
    if (u.sub !== null) q['sub'] = u.sub ? '1' : '0'
    if (u.status !== null) q['status'] = u.status
  }
  if (u.sort !== 'date' || u.dir !== 'desc') {
    q['sort'] = u.sort
    q['dir'] = u.dir
  }
  if (u.close) q['close'] = '1'
  return q
}

/** Whether a filter other than the text is set (what Clear filters resets, FEAT-SEARCH 3.6). */
export function filtersSet(u: SearchUrl, amountSet: boolean): boolean {
  return u.period !== 'all' || u.account !== null || u.status !== null || amountSet
}

/**
 * The order after a header was activated (FEAT-SEARCH 4.6): repeating reverses; another column
 * starts newest first for Date and ascending for the others.
 */
export function nextSort(u: SearchUrl, key: SearchSortKeyDto): SearchUrl {
  if (u.sort === key) return { ...u, dir: u.dir === 'asc' ? 'desc' : 'asc' }
  return { ...u, sort: key, dir: key === 'date' ? 'desc' : 'asc' }
}

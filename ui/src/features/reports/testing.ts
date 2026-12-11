/** Shared fixtures of the Reports area's tests. */
import type { DateText, ReportPeriodDto, ResolvedPeriodDto } from '@/api/generated/types'
import type { MockHandlers } from '@/api/mock'
import { BOOK, EUR, openBookHandlers } from '@/test/shell'

export const resolvedPeriod = (first: DateText, last: DateText): ResolvedPeriodDto => ({
  first,
  last,
  kind: 'month',
  buckets: [],
})

/**
 * A ready response of any report for `first..last`. Only the period is filled in: the report
 * bodies of later tasks bring their own fixtures.
 */
export const readyFor = (first: DateText, last: DateText): never =>
  ({ kind: 'ready', report: { period: resolvedPeriod(first, last) } }) as never

/** An open book whose reports all answer with the period they were asked for (as a stub). */
export function reportHandlers(o: { fiscalYearStart?: string } & MockHandlers = {}): MockHandlers {
  const { fiscalYearStart, ...over } = o
  const first = (p: ReportPeriodDto): DateText =>
    p.kind === 'custom' ? `${p.from}-01` : '2026-01-01'
  return openBookHandlers({
    book_overview: () => ({
      book: BOOK,
      settings: {
        default_currency: EUR,
        fiscal_year_start: fiscalYearStart ?? '01-01',
        price_policy: 'latest_on_or_before',
        stale_securities_days: 7,
        stale_currencies_days: 7,
      },
    }),
    report_net_worth: (r) => readyFor(first(r.period), '2026-12-31'),
    report_income_and_spending: (r) => readyFor(first(r.period), '2026-12-31'),
    report_where_the_money_goes: (r) => readyFor(first(r.period), '2026-12-31'),
    report_spending_over_time: (r) => readyFor(first(r.period), '2026-12-31'),
    ...over,
  })
}

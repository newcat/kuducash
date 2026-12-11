/** Shared fixtures of the Reports area's tests. */
import type {
  AggregateValuationDto,
  BalanceRowDto,
  DateText,
  MissingPriceDto,
  NetWorthPointDto,
  NetWorthResultDto,
  ReportPeriodDto,
  ResolvedPeriodDto,
  ValuationStatusDto,
} from '@/api/generated/types'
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

/** A value in the book's currency; `status` and `extra` make it incomplete or stale. */
export const agg = (
  amount: string,
  status: ValuationStatusDto = 'exact',
  extra: Partial<AggregateValuationDto> = {},
): AggregateValuationDto => ({
  status,
  known: { amount, commodity: EUR },
  unconverted: [],
  prices_used: [],
  ...extra,
})

/** One monthly net-worth point; `soFar` marks the running month. */
export function nwPoint(
  month: string,
  own: AggregateValuationDto,
  owe: AggregateValuationDto,
  net: AggregateValuationDto,
  soFar = false,
): NetWorthPointDto {
  return {
    bucket: { first: `${month}-01`, last: `${month}-28`, so_far: soFar, whole: !soFar },
    own,
    owe,
    net,
  }
}

/** A ready net-worth response over `points`, valued on `last` (the period's last day). */
export function netWorthReady(
  points: NetWorthPointDto[],
  o: {
    last?: DateText
    change?: AggregateValuationDto
    sheet?: BalanceRowDto[]
    missing?: MissingPriceDto[]
  } = {},
): NetWorthResultDto {
  const end = points[points.length - 1]
  return {
    kind: 'ready',
    report: {
      period: {
        first: points[0]?.bucket.first ?? '2026-01-01',
        last: o.last ?? '2026-12-31',
        kind: 'month',
        buckets: points.map((p) => p.bucket),
      },
      points,
      today_net: end?.net ?? agg('0.00'),
      change: o.change ?? agg('0.00'),
      balance_sheet: o.sheet ?? [],
      missing: o.missing ?? [],
      empty_period: false,
    },
  }
}

/** The default Net worth answer of `reportHandlers`: one month, all zero, over `first..last`. */
const netWorthFor = (first: DateText, last: DateText): NetWorthResultDto =>
  netWorthReady([nwPoint(first.slice(0, 7), agg('0.00'), agg('0.00'), agg('0.00'))], { last })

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
    report_net_worth: (r) => netWorthFor(first(r.period), '2026-12-31'),
    report_income_and_spending: (r) => readyFor(first(r.period), '2026-12-31'),
    report_where_the_money_goes: (r) => readyFor(first(r.period), '2026-12-31'),
    report_spending_over_time: (r) => readyFor(first(r.period), '2026-12-31'),
    ...over,
  })
}

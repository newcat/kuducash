/** Shared fixtures of the Reports area's tests. */
import type {
  AggregateValuationDto,
  BalanceRowDto,
  BarDto,
  CategoryRowDto,
  DateText,
  FlowBucketDto,
  LevelRowDto,
  IncomeSpendingResultDto,
  MissingPriceDto,
  NetWorthPointDto,
  NetWorthResultDto,
  ReportPeriodDto,
  ResolvedPeriodDto,
  SeriesRowDto,
  SpendingOverTimeResultDto,
  ValuationStatusDto,
  WhereMoneyGoesResultDto,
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

/** The default Income and spending answer of `reportHandlers`: one month, all zero. */
function incomeSpendingFor(first: DateText, last: DateText): IncomeSpendingResultDto {
  const zero = agg('0.00')
  const result = incomeSpendingReady([flowBucket(first.slice(0, 7), zero, zero, zero)], {
    income: zero,
    spending: zero,
    difference: zero,
  })
  if (result.kind === 'ready') {
    result.report.period = { ...result.report.period, first, last }
  }
  return result
}

/** The default Where the money goes answer of `reportHandlers`: no categories, over `first..last`. */
function whereMoneyGoesFor(
  first: DateText,
  last: DateText,
  side: 'spending' | 'income',
): WhereMoneyGoesResultDto {
  const result = whereMoneyGoesReady([], { side })
  if (result.kind === 'ready') result.report.period = { ...result.report.period, first, last }
  return result
}

/** One category's row of Spending over time; `account` null is Other. */
export const seriesRow = (
  account: string | null,
  colour: number,
  cells: AggregateValuationDto[],
  total: AggregateValuationDto,
  /** What is stacked per bucket; by default each cell, or zero where it is negative. */
  stack: AggregateValuationDto[] = cells.map((c) =>
    c.known.amount.startsWith('-') ? { ...c, known: { ...c.known, amount: '0' } } : c,
  ),
): SeriesRowDto => ({ account, colour, cells, stack, total })

/** A ready Spending over time response over monthly `buckets` ("2026-10", ...). */
export function spendingOverTimeReady(
  months: string[],
  series: SeriesRowDto[],
  o: {
    folded?: SeriesRowDto[]
    columnTotals: AggregateValuationDto[]
    total: AggregateValuationDto
    missing?: MissingPriceDto[]
  },
): SpendingOverTimeResultDto {
  const buckets = months.map((m) => ({
    first: `${m}-01`,
    last: `${m}-30`,
    so_far: false,
    whole: true,
  }))
  return {
    kind: 'ready',
    report: {
      period: {
        first: buckets[0]?.first ?? '2026-01-01',
        last: buckets[buckets.length - 1]?.last ?? '2026-12-31',
        kind: 'month',
        buckets,
      },
      series,
      folded: o.folded ?? [],
      column_totals: o.columnTotals,
      total: o.total,
      missing: o.missing ?? [],
      empty_period: false,
    },
  }
}

/** The default Spending over time answer of `reportHandlers`: one month, no categories. */
function spendingOverTimeFor(first: DateText, last: DateText): SpendingOverTimeResultDto {
  const zero = agg('0.00')
  const result = spendingOverTimeReady([first.slice(0, 7)], [], {
    columnTotals: [zero],
    total: zero,
  })
  if (result.kind === 'ready') result.report.period = { ...result.report.period, first, last }
  return result
}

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
    report_income_and_spending: (r) => incomeSpendingFor(first(r.period), '2026-12-31'),
    report_where_the_money_goes: (r) => whereMoneyGoesFor(first(r.period), '2026-12-31', r.side),
    report_spending_over_time: (r) => spendingOverTimeFor(first(r.period), '2026-12-31'),
    ...over,
  })
}

/** One monthly flow bucket of Income and spending. */
export function flowBucket(
  month: string,
  income: AggregateValuationDto,
  spending: AggregateValuationDto,
  difference: AggregateValuationDto,
  soFar = false,
): FlowBucketDto {
  return {
    bucket: { first: `${month}-01`, last: `${month}-30`, so_far: soFar, whole: !soFar },
    income,
    spending,
    difference,
  }
}

/** A ready Income and spending response over `buckets`, with the period's totals. */
export function incomeSpendingReady(
  buckets: FlowBucketDto[],
  o: {
    income: AggregateValuationDto
    spending: AggregateValuationDto
    difference: AggregateValuationDto
    statement?: CategoryRowDto[]
    missing?: MissingPriceDto[]
  },
): IncomeSpendingResultDto {
  return {
    kind: 'ready',
    report: {
      period: {
        first: buckets[0]?.bucket.first ?? '2026-01-01',
        last: buckets[buckets.length - 1]?.bucket.last ?? '2026-12-31',
        kind: 'month',
        buckets: buckets.map((b) => b.bucket),
      },
      buckets,
      income: o.income,
      spending: o.spending,
      difference: o.difference,
      income_statement: o.statement ?? [],
      missing: o.missing ?? [],
      empty_period: false,
    },
  }
}

/** A ready Where the money goes response over 2026-01-01..2026-12-31 with the given level. */
export function whereMoneyGoesReady(
  bars: BarDto[],
  o: {
    rows?: LevelRowDto[]
    total?: AggregateValuationDto
    side?: 'spending' | 'income'
    category?: string | null
    path?: string[]
    missing?: MissingPriceDto[]
  } = {},
): WhereMoneyGoesResultDto {
  return {
    kind: 'ready',
    report: {
      period: { first: '2026-01-01', last: '2026-12-31', kind: 'month', buckets: [] },
      side: o.side ?? 'spending',
      category: o.category ?? null,
      path: o.path ?? [],
      bars,
      rows: o.rows ?? [],
      total: o.total ?? agg('0.00'),
      missing: o.missing ?? [],
      empty_period: false,
    },
  }
}

import type { LocationQuery } from 'vue-router'
import type { MonthText, ReportPeriodDto, ReportSideDto } from '@/api/generated/types'

/** The four reports, in tab order (FEAT-REPORTS-BASIC 1.2). */
export const REPORT_IDS = [
  'net-worth',
  'income-and-spending',
  'where-the-money-goes',
  'spending-over-time',
] as const
export type ReportId = (typeof REPORT_IDS)[number]

export function isReportId(v: unknown): v is ReportId {
  return REPORT_IDS.includes(v as ReportId)
}

export type PeriodChoice = ReportPeriodDto['kind']

/**
 * What a report route holds (FEAT-REPORTS-BASIC 1.2, 6): the period, and for Where the money
 * goes the side and the category drilled into. Ids only; never amounts or names.
 */
export interface ReportUrl {
  period: ReportPeriodDto
  side: ReportSideDto
  category: string | null
}

export const DEFAULT_PERIOD: Readonly<ReportPeriodDto> = Object.freeze({ kind: 'last_12_months' })

export const DEFAULT_REPORT_URL: Readonly<ReportUrl> = Object.freeze({
  period: DEFAULT_PERIOD,
  side: 'spending',
  category: null,
})

const SIMPLE: readonly PeriodChoice[] = [
  'last_12_months',
  'this_year',
  'last_year',
  'last_3_years',
  'all_time',
  'this_fiscal_year',
  'last_fiscal_year',
]
const MONTH = /^\d{4}-(0[1-9]|1[0-2])$/

export const isMonth = (v: string | null): v is MonthText => v !== null && MONTH.test(v)

function one(q: Record<string, unknown>, key: string): string | null {
  const v = q[key]
  const first: unknown = Array.isArray(v) ? (v as unknown[])[0] : v
  return typeof first === 'string' && first !== '' ? first : null
}

/** The period of a query record; anything unreadable is Last 12 months. */
export function parsePeriod(q: Record<string, unknown>): ReportPeriodDto {
  const kind = one(q, 'period')
  if (kind === 'custom') {
    const from = one(q, 'from')
    const to = one(q, 'to')
    // "To" before "from" is as unreadable as a bad month.
    return isMonth(from) && isMonth(to) && from <= to
      ? { kind: 'custom', from, to }
      : DEFAULT_PERIOD
  }
  const found = SIMPLE.find((p) => p === kind)
  return found === undefined ? DEFAULT_PERIOD : ({ kind: found } as ReportPeriodDto)
}

/** The period part of a route's query: `period`, and `from` and `to` for a custom one. */
export function periodQuery(p: ReportPeriodDto): Record<string, string> {
  return p.kind === 'custom' ? { period: 'custom', from: p.from, to: p.to } : { period: p.kind }
}

/** The route's state; unknown values fall back to Last 12 months, spending and no category. */
export function parseReportUrl(q: LocationQuery): ReportUrl {
  const side = one(q, 'side')
  return {
    period: parsePeriod(q),
    side: side === 'income' ? 'income' : 'spending',
    category: one(q, 'category'),
  }
}

/** The query of a report's route. Side and category belong to Where the money goes only. */
export function reportQuery(u: ReportUrl, report: ReportId): Record<string, string> {
  const q = periodQuery(u.period)
  if (report === 'where-the-money-goes') {
    q['side'] = u.side
    if (u.category !== null) q['category'] = u.category
  }
  return q
}

/** The period choices offered; the fiscal ones only when the year doesn't start on 1 January. */
export function periodChoices(fiscalStart: string): PeriodChoice[] {
  const base: PeriodChoice[] = [
    'last_12_months',
    'this_year',
    'last_year',
    'last_3_years',
    'all_time',
  ]
  if (fiscalStart !== '01-01') base.push('this_fiscal_year', 'last_fiscal_year')
  return [...base, 'custom']
}

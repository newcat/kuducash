// @vitest-environment node
import { describe, expect, it } from 'vitest'
import type { ReportPeriodDto } from '@/api/generated/types'
import { parseReportUrl, periodChoices, reportQuery, type ReportId, type ReportUrl } from './url'

const PERIODS: ReportPeriodDto[] = [
  { kind: 'last_12_months' },
  { kind: 'this_year' },
  { kind: 'last_year' },
  { kind: 'last_3_years' },
  { kind: 'all_time' },
  { kind: 'this_fiscal_year' },
  { kind: 'last_fiscal_year' },
  { kind: 'custom', from: '2025-03', to: '2026-02' },
]

const url = (period: ReportPeriodDto, o: Partial<ReportUrl> = {}): ReportUrl => ({
  period,
  side: 'spending',
  category: null,
  ...o,
})

describe('report url', () => {
  it.each(PERIODS)('round-trips the period $kind', (period) => {
    const q = reportQuery(url(period), 'net-worth')
    expect(parseReportUrl(q).period).toEqual(period)
  })

  it('names the period in the query', () => {
    expect(reportQuery(url({ kind: 'last_year' }), 'net-worth')).toEqual({ period: 'last_year' })
    expect(reportQuery(url(PERIODS[7] as ReportPeriodDto), 'net-worth')).toEqual({
      period: 'custom',
      from: '2025-03',
      to: '2026-02',
    })
  })

  it('falls back to Last 12 months for unknown or bad values', () => {
    const fallback = { kind: 'last_12_months' }
    expect(parseReportUrl({}).period).toEqual(fallback)
    expect(parseReportUrl({ period: 'nonsense' }).period).toEqual(fallback)
    expect(parseReportUrl({ period: 'custom', from: '2026-13', to: '2026-02' }).period).toEqual(
      fallback,
    )
    expect(parseReportUrl({ period: 'custom', from: '2026-01' }).period).toEqual(fallback)
    expect(parseReportUrl({ period: 'custom', from: '2026-05', to: '2026-02' }).period).toEqual(
      fallback,
    )
    expect(parseReportUrl({ period: ['this_year', 'x'] }).period).toEqual({ kind: 'this_year' })
  })

  it('keeps side and category for Where the money goes only', () => {
    const u = url({ kind: 'this_year' }, { side: 'income', category: 'salary' })
    expect(reportQuery(u, 'where-the-money-goes')).toEqual({
      period: 'this_year',
      side: 'income',
      category: 'salary',
    })
    for (const r of ['net-worth', 'income-and-spending', 'spending-over-time'] as ReportId[])
      expect(reportQuery(u, r)).toEqual({ period: 'this_year' })
  })

  it('reads side and category, defaulting to spending and none', () => {
    expect(parseReportUrl({ side: 'income', category: 'salary' })).toMatchObject({
      side: 'income',
      category: 'salary',
    })
    expect(parseReportUrl({ side: 'x' })).toMatchObject({ side: 'spending', category: null })
  })

  it('offers the fiscal periods only when the year does not start on 1 January', () => {
    expect(periodChoices('01-01')).toEqual([
      'last_12_months',
      'this_year',
      'last_year',
      'last_3_years',
      'all_time',
      'custom',
    ])
    expect(periodChoices('04-01')).toContain('this_fiscal_year')
    expect(periodChoices('04-01')).toContain('last_fiscal_year')
  })
})

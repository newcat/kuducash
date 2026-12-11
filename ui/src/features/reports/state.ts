import { readBookState, writeBookState } from '@/stores/book-storage'
import type { ReportPeriodDto } from '@/api/generated/types'
import {
  DEFAULT_PERIOD,
  isReportId,
  parsePeriod,
  periodQuery,
  reportQuery,
  type ReportId,
  type ReportUrl,
} from './url'

/** The period viewed last in this book on this device; Last 12 months when there is none. */
export function lastReportPeriod(bookId: string): ReportPeriodDto {
  const stored = readBookState(bookId).reportPeriod
  return stored === undefined ? DEFAULT_PERIOD : parsePeriod(stored)
}

/**
 * The route of the report viewed last in this book on this device, with its period; Net worth
 * the first time (FEAT-REPORTS-BASIC 1.1, 2.5).
 */
export function lastReportRoute(bookId: string): string {
  const state = readBookState(bookId)
  const report = isReportId(state.lastReport) ? state.lastReport : 'net-worth'
  if (state.reportPeriod === undefined) return `/reports/${report}`
  const query = new URLSearchParams(periodQuery(lastReportPeriod(bookId))).toString()
  return `/reports/${report}?${query}`
}

/** Remembers the report and its period for this book on this device. */
export function rememberReport(bookId: string, report: ReportId, u: ReportUrl): void {
  const { period, from, to } = reportQuery(u, report)
  writeBookState(bookId, {
    lastReport: report,
    reportPeriod: { period: period ?? 'last_12_months', ...(from && to ? { from, to } : {}) },
  })
}

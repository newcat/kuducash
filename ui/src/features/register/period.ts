import type { DateText } from '@/api/generated/types'
import { parseCount } from '@/i18n/parse/count'
import type { PeriodChoice } from '@/stores/register-filters'

/** A date range for the register's filter; `null` is open-ended. */
export interface DateRange {
  from: DateText | null
  to: DateText | null
}

const pad = (n: number) => String(n).padStart(2, '0')
const iso = (y: number, m: number, d: number): DateText => `${String(y)}-${pad(m)}-${pad(d)}`

function daysIn(year: number, month: number): number {
  return new Date(Date.UTC(year, month, 0)).getUTCDate()
}

/** The day before a calendar date, as calendar arithmetic (no time zones). */
function dayBefore(y: number, m: number, d: number): DateText {
  const t = new Date(Date.UTC(y, m - 1, d - 1))
  return iso(t.getUTCFullYear(), t.getUTCMonth() + 1, t.getUTCDate())
}

/** The fiscal year start in `year`; 29 Feb becomes 28 Feb in other years. */
function fiscalStart(
  year: number,
  start: { month: number; day: number },
): [number, number, number] {
  return [year, start.month, Math.min(start.day, daysIn(year, start.month))]
}

function fiscalYear(year: number, start: { month: number; day: number }): DateRange {
  const [y, m, d] = fiscalStart(year, start)
  const [ny, nm, nd] = fiscalStart(year + 1, start)
  return { from: iso(y, m, d), to: dayBefore(ny, nm, nd) }
}

/**
 * The dates of a Period choice (FEAT-REGISTER 9.1), relative to the device's `today`.
 * Fiscal years start on the book's `fiscal_year_start`.
 */
export function periodRange(
  choice: PeriodChoice,
  today: DateText,
  fiscalYearStart: { month: number; day: number },
  custom?: DateRange,
): DateRange {
  const [y, m] = today.split('-').map((part) => parseCount(part, 1)) as [number, number]
  switch (choice) {
    case 'all':
      return { from: null, to: null }
    case 'custom':
      return { from: custom?.from ?? null, to: custom?.to ?? null }
    case 'this_month':
      return { from: iso(y, m, 1), to: iso(y, m, daysIn(y, m)) }
    case 'last_month': {
      const [py, pm] = m === 1 ? [y - 1, 12] : [y, m - 1]
      return { from: iso(py, pm, 1), to: iso(py, pm, daysIn(py, pm)) }
    }
    case 'this_year':
      return { from: iso(y, 1, 1), to: iso(y, 12, 31) }
    case 'last_year':
      return { from: iso(y - 1, 1, 1), to: iso(y - 1, 12, 31) }
    case 'this_fiscal_year':
    case 'last_fiscal_year': {
      const current = fiscalYear(y, fiscalYearStart)
      const startYear = today >= (current.from as string) ? y : y - 1
      return fiscalYear(choice === 'this_fiscal_year' ? startYear : startYear - 1, fiscalYearStart)
    }
  }
}

/** The book's `MM-DD` fiscal year start; 1 January when it can't be read. */
export function parseFiscalStart(text: string | undefined): { month: number; day: number } {
  const match = /^(\d{2})-(\d{2})$/.exec(text ?? '')
  if (!match) return { month: 1, day: 1 }
  return { month: parseCount(match[1], 1), day: parseCount(match[2], 1) }
}

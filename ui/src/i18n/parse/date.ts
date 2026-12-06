import type { DateText } from '@/api/generated/types'
import { separatorsFor } from './separators'

export type DateParse =
  { ok: true; value: DateText } | { ok: false; error: 'invalid' | 'out_of_range' }

/** Year, month and day of a canonical `YYYY-MM-DD` date. */
export function dateParts(date: DateText): [number, number, number] {
  const [y = '1970', m = '1', d = '1'] = date.split('-')
  return [Number(y), Number(m), Number(d)]
}

/**
 * The 100-year window that holds a two-digit year (NFR-I18N 5.4): in 2026, 47 → 1947,
 * 46 → 2046 and 26 → 2026, so the window is 1947–2046.
 */
export function expandYear(twoDigit: number, currentYear: number): number {
  const start = currentYear - 79
  let year = Math.floor(start / 100) * 100 + twoDigit
  if (year < start) year += 100
  return year
}

const isLeap = (y: number) => (y % 4 === 0 && y % 100 !== 0) || y % 400 === 0
const DAYS = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
const daysIn = (y: number, m: number) => (m === 2 && isLeap(y) ? 29 : (DAYS[m - 1] ?? 0))

const pad = (n: number, w: number) => String(n).padStart(w, '0')

function build(y: number, m: number, d: number): DateParse {
  if (m < 1 || m > 12 || d < 1 || d > daysIn(y, m)) return { ok: false, error: 'invalid' }
  if (y < 1900 || y > 9999) return { ok: false, error: 'out_of_range' }
  return { ok: true, value: `${pad(y, 4)}-${pad(m, 2)}-${pad(d, 2)}` }
}

const orders = new Map<string, ('day' | 'month' | 'year')[]>()

/** The order of day, month and year in the locale's short date. */
function orderOf(locale: string) {
  let order = orders.get(locale)
  if (!order) {
    order = new Intl.DateTimeFormat(locale, { year: 'numeric', month: '2-digit', day: '2-digit' })
      .formatToParts(new Date(Date.UTC(2026, 10, 28)))
      .map((p) => p.type)
      .filter((t): t is 'day' | 'month' | 'year' => t === 'day' || t === 'month' || t === 'year')
    orders.set(locale, order)
  }
  return order
}

/** A date typed or pasted: ISO 8601 always, otherwise the locale's short order (5.4). */
export function parseDateText(
  text: string,
  locale: string,
  iso: boolean,
  currentYear: number,
): DateParse {
  const digits = separatorsFor(locale).digits
  let ascii = ''
  for (const ch of text.trim()) ascii += digits.includes(ch) ? String(digits.indexOf(ch)) : ch
  const isoMatch = /^(\d{4})-(\d{1,2})-(\d{1,2})$/.exec(ascii)
  if (isoMatch) return build(Number(isoMatch[1]), Number(isoMatch[2]), Number(isoMatch[3]))
  if (iso) return { ok: false, error: 'invalid' }
  const groups = ascii.split(/[^\d]+/).filter((g) => g !== '')
  if (groups.length !== 3 || !/^[\d\s./\-,]+$/.test(ascii)) return { ok: false, error: 'invalid' }
  const order = orderOf(locale)
  const value = (part: 'day' | 'month' | 'year') => groups[order.indexOf(part)] ?? ''
  const yearText = value('year')
  let year: number
  if (yearText.length === 2) year = expandYear(Number(yearText), currentYear)
  else if (yearText.length === 4) year = Number(yearText)
  else return { ok: false, error: 'invalid' }
  return build(year, Number(value('month')), Number(value('day')))
}

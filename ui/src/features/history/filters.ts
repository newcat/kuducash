import type { LocationQuery } from 'vue-router'
import type { DateText, HistoryFilterDto, HistoryTypeDto } from '@/api/generated/types'
import { parseCount } from '@/i18n/parse/count'
import { dateParts } from '@/i18n/parse/date'

/** The filters of `/history` as the URL holds them (FEAT-HISTORY 2.1, plan decision 7). */
export interface HistoryUrlFilter {
  /** Inclusive local calendar dates of `recorded_at`. */
  from?: DateText
  to?: DateText
  type?: HistoryTypeDto
  account?: string
  reconciledSince?: number
}

export type HistoryPeriod = 'all' | 'today' | 'last7' | 'last30' | 'custom'

const TYPES: readonly HistoryTypeDto[] = ['transactions', 'accounts', 'prices', 'book']

const pad = (n: number) => String(n).padStart(2, '0')

function one(v: LocationQuery[string] | undefined): string | undefined {
  return typeof v === 'string' && v !== '' ? v : undefined
}

/** A canonical `YYYY-MM-DD` that names a real day. */
function isDate(s: string): s is DateText {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(s)) return false
  const [y, m, d] = dateParts(s)
  const t = new Date(Date.UTC(y, m - 1, d))
  return t.getUTCFullYear() === y && t.getUTCMonth() === m - 1 && t.getUTCDate() === d
}

/** Calendar arithmetic, no time zones. */
export function addDays(date: DateText, days: number): DateText {
  const [y, m, d] = dateParts(date)
  const t = new Date(Date.UTC(y, m - 1, d + days))
  return `${String(t.getUTCFullYear()).padStart(4, '0')}-${pad(t.getUTCMonth() + 1)}-${pad(t.getUTCDate())}`
}

/** The filters in a `/history` query; an unparsable parameter is dropped. */
export function parseHistoryQuery(q: LocationQuery): HistoryUrlFilter {
  const f: HistoryUrlFilter = {}
  const from = one(q.from)
  const to = one(q.to)
  const type = one(q.type)
  const account = one(q.account)
  const since = one(q.reconciled_since)
  if (from && isDate(from)) f.from = from
  if (to && isDate(to)) f.to = to
  if (type && (TYPES as readonly string[]).includes(type)) f.type = type as HistoryTypeDto
  if (account) f.account = account
  const seq = parseCount(since, -1)
  // The reconcile point belongs to one account (FEAT-HISTORY 6.1).
  if (seq >= 0 && f.account) f.reconciledSince = seq
  return f
}

/** The query parameters of `f`, for `router.replace`. */
export function historyQueryOf(f: HistoryUrlFilter): Record<string, string> {
  const q: Record<string, string> = {}
  if (f.from) q.from = f.from
  if (f.to) q.to = f.to
  if (f.type) q.type = f.type
  if (f.account) q.account = f.account
  if (f.reconciledSince !== undefined) q.reconciled_since = String(f.reconciledSince)
  return q
}

/** The dates of a preset period relative to the device's `today`; `null` for All and Custom. */
export function presetDates(
  p: HistoryPeriod,
  today: DateText,
): { from: DateText; to: DateText } | null {
  switch (p) {
    case 'today':
      return { from: today, to: today }
    case 'last7':
      return { from: addDays(today, -6), to: today }
    case 'last30':
      return { from: addDays(today, -29), to: today }
    default:
      return null
  }
}

/** The preset whose dates match `f` today, else Custom; All without dates. */
export function periodOf(f: HistoryUrlFilter, today: DateText): HistoryPeriod {
  if (!f.from && !f.to) return 'all'
  for (const p of ['today', 'last7', 'last30'] as const) {
    const dates = presetDates(p, today)
    if (dates && dates.from === f.from && dates.to === f.to) return p
  }
  return 'custom'
}

function zoneParts(tz: string | undefined) {
  return new Intl.DateTimeFormat('en-US', {
    timeZone: tz,
    year: 'numeric',
    month: 'numeric',
    day: 'numeric',
    hour: 'numeric',
    minute: 'numeric',
    second: 'numeric',
    hourCycle: 'h23',
  })
}

function part(parts: Intl.DateTimeFormatPart[], type: Intl.DateTimeFormatPartTypes): number {
  return parseCount(parts.find((p) => p.type === type)?.value, 0)
}

/** How far the zone's wall clock is ahead of UTC at the instant `utcMs`. */
function offsetMs(utcMs: number, tz: string | undefined): number {
  const parts = zoneParts(tz).formatToParts(new Date(utcMs))
  const y = part(parts, 'year')
  const wall = new Date(0)
  wall.setUTCFullYear(y, part(parts, 'month') - 1, part(parts, 'day'))
  wall.setUTCHours(part(parts, 'hour'), part(parts, 'minute'), part(parts, 'second'), 0)
  return wall.getTime() - Math.floor(utcMs / 1000) * 1000
}

/** The UTC instant of midnight at the start of `date` in the time zone `tz` (the device's). */
export function zonedMidnight(date: DateText, tz?: string): string {
  const [y, m, d] = dateParts(date)
  const guess = Date.UTC(y, m - 1, d)
  // Two passes settle the offset when midnight is near a daylight-saving change.
  let t = guess - offsetMs(guess, tz)
  t = guess - offsetMs(t, tz)
  return new Date(t).toISOString().replace(/\.\d{3}Z$/, 'Z')
}

/** The calendar date of an instant in the time zone `tz` (the device's). */
export function localDate(instant: Date, tz?: string): DateText {
  const parts = zoneParts(tz).formatToParts(instant)
  return `${String(part(parts, 'year')).padStart(4, '0')}-${pad(part(parts, 'month'))}-${pad(part(parts, 'day'))}`
}

/**
 * The request filter: local dates become instants, `to` exclusive at the next local midnight
 * (plan decision 7). That is date handling, not accounting.
 */
export function toFilterDto(f: HistoryUrlFilter, tz?: string): HistoryFilterDto {
  return {
    from: f.from ? zonedMidnight(f.from, tz) : null,
    to: f.to ? zonedMidnight(addDays(f.to, 1), tz) : null,
    origin: null,
    command: null,
    entity_type: f.type ?? null,
    account: f.account ?? null,
    reconciled_since: f.reconciledSince ?? null,
  }
}

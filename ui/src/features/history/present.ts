import type { DateText, HistoryRowDto, SummaryDto, TimestampText } from '@/api/generated/types'
import type { FormatContext, Translate } from '@/i18n/context'
import { numberFormat } from '@/i18n/format/cache'
import { formatDate } from '@/i18n/format/date'
import { msg } from '@/i18n/msg'
import { parseCount } from '@/i18n/parse/count'
import { addDays, localDate } from './filters'

/** A day heading in the history list (FEAT-HISTORY 3.3). */
export interface DayDivider {
  kind: 'day'
  date: DateText
}

export type HistoryListRow = HistoryRowDto | DayDivider

export function isDivider(r: HistoryListRow): r is DayDivider {
  return 'kind' in r && r.kind === 'day'
}

/** Rows grouped under a heading per local calendar day, newest first as given. */
export function withDayDividers(rows: HistoryRowDto[], tz?: string): HistoryListRow[] {
  const out: HistoryListRow[] = []
  let day: DateText | null = null
  for (const row of rows) {
    const d = localDate(new Date(row.recorded_at), tz)
    if (d !== day) {
      out.push({ kind: 'day', date: d })
      day = d
    }
    out.push(row)
  }
  return out
}

/** "Today", "Yesterday", or the date (NFR-I18N 5.1). */
export function dayLabel(
  date: DateText,
  now: Date,
  ctx: FormatContext,
  t: Translate,
  tz?: string,
): string {
  const today = localDate(now, tz)
  if (date === today) return t(msg('history.day.today'))
  if (date === addDays(today, -1)) return t(msg('history.day.yesterday'))
  return formatDate(date, ctx, 'medium')
}

/** Relative within the last hour ("5 minutes ago"), otherwise the time of day. */
export function timeLabel(ts: TimestampText, now: Date, ctx: FormatContext, tz?: string): string {
  const seconds = (now.getTime() - new Date(ts).getTime()) / 1000
  if (seconds >= 0 && seconds < 3600) {
    const rtf = new Intl.RelativeTimeFormat(ctx.formats, { numeric: 'auto' })
    return seconds < 60 ? rtf.format(0, 'second') : rtf.format(-Math.floor(seconds / 60), 'minute')
  }
  return new Intl.DateTimeFormat(ctx.formats, {
    hour: 'numeric',
    minute: '2-digit',
    timeZone: tz,
  }).format(new Date(ts))
}

/** The summary; undo and redo read "Undid: …" and "Redid: …" with their target's summary. */
/** Summary params that are counts, written in the locale's digits (NFR-I18N). */
const COUNT_PARAMS = new Set(['count', 'accounts', 'transactions', 'prices', 'problems', 'repairs'])

export function summaryText(summary: SummaryDto, t: Translate, format?: FormatContext): string {
  const params: Record<string, string> = { ...summary.params }
  if (format) {
    const n = numberFormat(format.formats, { maximumFractionDigits: 0 })
    for (const [k, v] of Object.entries(params)) {
      const count = COUNT_PARAMS.has(k) ? parseCount(v, -1) : -1
      if (count >= 0) params[k] = n.format(count)
    }
  }
  // A message with plural forms picks one by the number `n` (vue-i18n); `count` stays the
  // text shown, formatted for the locale.
  const plural = parseCount(summary.params.count ?? '', -1)
  const tn = t as unknown as (key: string, params?: Record<string, string | number>) => string
  const named: Record<string, string | number> = plural >= 0 ? { ...params, n: plural } : params
  const target = params.target_key
  if ((summary.key === 'history.undo' || summary.key === 'history.redo') && target) {
    return t(summary.key, { ...params, target: t(target, params) })
  }
  return tn(summary.key, named)
}

function originText(origin: string, t: Translate): string {
  if (origin.startsWith('import:'))
    return t(msg('history.origin.import'), { importer: origin.slice('import:'.length) })
  switch (origin) {
    case 'desktop':
      return t(msg('history.origin.desktop'))
    case 'web':
      return t(msg('history.origin.web'))
    case 'system':
      return t(msg('history.origin.system'))
    default:
      return origin
  }
}

/**
 * The origin (FEAT-HISTORY 3.3): imports always; in expert mode every origin, after the
 * entry's `#seq` and command name.
 */
export function originLabel(row: HistoryRowDto, expert: boolean, t: Translate): string | null {
  if (expert) return `#${String(row.seq)} · ${row.command} · ${originText(row.origin, t)}`
  return row.origin.startsWith('import:') ? originText(row.origin, t) : null
}

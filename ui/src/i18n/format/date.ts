import type { DateText, TimestampText } from '@/api/generated/types'
import type { FormatContext } from '../context'
import { dateParts } from '../parse/date'
import { dateFormat } from './cache'

export type DateStyle = 'short' | 'medium' | 'long'

const STYLES: Record<DateStyle, Intl.DateTimeFormatOptions> = {
  short: { year: 'numeric', month: '2-digit', day: '2-digit' },
  medium: { year: 'numeric', month: 'short', day: 'numeric' },
  long: { weekday: 'long', year: 'numeric', month: 'long', day: 'numeric' },
}

/**
 * A calendar date. It is formatted as midnight UTC in UTC, so no time zone can move it
 * to another day (NFR-I18N 5.1).
 */
export function formatDate(date: DateText, ctx: FormatContext, style: DateStyle): string {
  const [y, m, d] = dateParts(date)
  const instant = new Date(Date.UTC(y, m - 1, d))
  instant.setUTCFullYear(y) // Date.UTC maps years 0–99 to 1900–1999
  if (ctx.dateFormat === 'iso') {
    if (style !== 'long') return date
    const weekday = dateFormat(ctx.language, { weekday: 'long', timeZone: 'UTC' }).format(instant)
    return `${date} (${weekday})`
  }
  return dateFormat(ctx.formats, { ...STYLES[style], timeZone: 'UTC' }).format(instant)
}

/** A UTC timestamp in the device's time zone (NFR-I18N 5.3). */
export function formatTimestamp(ts: TimestampText, ctx: FormatContext): string {
  // Not cached: the device time zone can change while the app runs.
  const options: Intl.DateTimeFormatOptions = { hour: 'numeric', minute: '2-digit' }
  if (ctx.dateFormat === 'iso') {
    const instant = new Date(ts)
    const p = (n: number) => String(n).padStart(2, '0')
    const day = `${String(instant.getFullYear())}-${p(instant.getMonth() + 1)}-${p(instant.getDate())}`
    return `${day} ${new Intl.DateTimeFormat(ctx.formats, options).format(instant)}`
  }
  return new Intl.DateTimeFormat(ctx.formats, { ...STYLES.medium, ...options }).format(new Date(ts))
}

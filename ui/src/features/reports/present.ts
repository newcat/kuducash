import type { RouteLocationRaw } from 'vue-router'
import type {
  AggregateValuationDto,
  BucketDto,
  BucketKindDto,
  DecimalText,
  MissingPriceDto,
} from '@/api/generated/types'
import type { FormatContext, Translate } from '@/i18n/context'
import { dateFormat } from '@/i18n/format/cache'
import { dateParts } from '@/i18n/parse/date'
import { DEFAULT_SEARCH_URL, searchQuery } from '@/features/search/url'

/** Midnight UTC of a calendar date: no time zone can move it to another month (NFR-I18N 5.1). */
function instant(date: string): Date {
  const [y, m, d] = dateParts(date)
  const at = new Date(Date.UTC(y, m - 1, d))
  at.setUTCFullYear(y)
  return at
}

const fmt = (ctx: FormatContext, o: Intl.DateTimeFormatOptions) =>
  dateFormat(ctx.formats, { ...o, timeZone: 'UTC' })

const iso = (date: string, ctx: FormatContext): boolean => ctx.dateFormat === 'iso' && !!date

export function monthYear(date: string, ctx: FormatContext): string {
  if (iso(date, ctx)) return date.slice(0, 7)
  return fmt(ctx, { month: 'short', year: 'numeric' }).format(instant(date))
}

function monthOnly(date: string, ctx: FormatContext): string {
  if (iso(date, ctx)) return date.slice(5, 7)
  // The month as it reads next to a year ("März", not the standalone "Mär").
  const parts = fmt(ctx, { month: 'short', year: 'numeric' }).formatToParts(instant(date))
  return parts.find((p) => p.type === 'month')?.value ?? ''
}

/** "Mar–Dec 2006", "Nov 2025–Feb 2026", or "Jun 2026" when both ends are one month. */
function monthRange(first: string, last: string, ctx: FormatContext): string {
  if (first.slice(0, 7) === last.slice(0, 7)) return monthYear(first, ctx)
  if (first.slice(0, 4) === last.slice(0, 4)) {
    return `${monthOnly(first, ctx)}–${monthYear(last, ctx)}`
  }
  return `${monthYear(first, ctx)}–${monthYear(last, ctx)}`
}

/**
 * The label of a bucket (decision 12): "Nov 2026"; "2006"; "Mar–Dec 2006" for a partial year;
 * the running bucket gets "so far". The core decides the dates and flags, this only formats.
 */
export function bucketLabel(
  b: BucketDto,
  kind: BucketKindDto,
  ctx: FormatContext,
  t: Translate,
): string {
  let label: string
  if (kind === 'month') label = monthYear(b.first, ctx)
  else if (b.whole || b.so_far) label = b.first.slice(0, 4)
  else label = monthRange(b.first, b.last, ctx)
  // A year that is both partial and running reads "2026 so far".
  return b.so_far ? t('reports.so_far', { label }) : label
}

/** A run of buckets as a period: months "Jan–Mar 2026", years "2006–2008". */
function rangeLabel(first: BucketDto, last: BucketDto, kind: BucketKindDto, ctx: FormatContext) {
  if (kind === 'month') return monthRange(first.first, last.last, ctx)
  const a = first.first.slice(0, 4)
  const z = last.first.slice(0, 4)
  return a === z ? a : `${a}–${z}`
}

/** "VWCE (Jan–Mar 2026, Jun 2026); BTC (Feb 2026)": every commodity with every run (decision 10). */
export function missingMessage(
  missing: readonly MissingPriceDto[],
  buckets: readonly BucketDto[],
  kind: BucketKindDto,
  ctx: FormatContext,
): string {
  return missing
    .map((m) => {
      const runs = m.ranges.flatMap((r) => {
        const first = buckets[r.first_bucket]
        const last = buckets[r.last_bucket]
        return first && last ? [rangeLabel(first, last, kind, ctx)] : []
      })
      return `${m.code} (${runs.join(', ')})`
    })
    .join('; ')
}

/** The width one axis label needs, in pixels, with its gap. */
const LABEL_WIDTH_PX = 40

/** How many buckets apart axis labels sit so that none overlap: every 1st, 2nd or 3rd. */
export function thinLabels(count: number, widthPx: number): 1 | 2 | 3 {
  const step = Math.ceil((count * LABEL_WIDTH_PX) / Math.max(widthPx, 1))
  return step <= 1 ? 1 : step === 2 ? 2 : 3
}

/**
 * Where a click or Enter on a bar leads (decision 14): Search over the bucket's dates, and for a
 * category its id with `sub` saying whether its sub-categories are included.
 */
export function searchLink(b: BucketDto, account?: { id: string; sub: boolean }): RouteLocationRaw {
  return {
    path: '/search',
    query: searchQuery({
      ...DEFAULT_SEARCH_URL,
      period: 'custom',
      from: b.first,
      to: b.last,
      account: account?.id ?? null,
      sub: account ? account.sub : null,
    }),
  }
}

/**
 * "Saved €1,670.00" or "Spent €80.00 more": the core's sign picks the words, the text drops it.
 * `money` formats an unsigned amount.
 */
export function outcomeText(
  v: AggregateValuationDto,
  key: 'saved' | 'spent_short' | 'spent_long',
  money: (amount: DecimalText, commodity: string) => string,
  t: Translate,
): string {
  const amount = v.known.amount
  const shown = money(amount.startsWith('-') ? amount.slice(1) : amount, v.known.commodity)
  return t(`reports.income_spending.${key}`, { amount: shown })
}

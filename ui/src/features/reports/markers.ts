import type { AggregateValuationDto } from '@/api/generated/types'
import type { FormatContext, Translate } from '@/i18n/context'
import type { CommodityView } from '@/i18n/format/commodity'
import { formatDate } from '@/i18n/format/date'
import { formatMoney } from '@/i18n/format/money'
import { totalMarker } from '@/features/search/present'

/** The warning of one value: what the icon's text says, and which kind it is (3.5). */
export interface ValueMarker {
  kind: 'incomplete' | 'stale'
  text: string
}

/**
 * The marker of a value, or null for an exact or converted one. An incomplete value names what
 * is left out; a stale one names the date of the oldest price used. The chart shows the first
 * kind only; both appear in tooltips and tables (3.5).
 */
export function valueMarker(
  v: AggregateValuationDto,
  commodity: (id: string) => CommodityView,
  ctx: FormatContext,
  t: Translate,
): ValueMarker | null {
  const marker = totalMarker(v)
  if (marker === 'incomplete') {
    const list = v.unconverted
      .map((m) => formatMoney(m.amount, commodity(m.commodity), ctx))
      .join(', ')
    return { kind: 'incomplete', text: t('reports.marker.incomplete', { list }) }
  }
  if (marker === 'stale') {
    const oldest = v.prices_used.map((p) => p.date).sort()[0]
    return {
      kind: 'stale',
      text: t('shell.tree.stale', { date: oldest ? formatDate(oldest, ctx, 'medium') : '' }),
    }
  }
  return null
}

import type {
  CommodityDto,
  DateText,
  DecimalText,
  PriceListRowDto,
  PriceSourceDto,
} from '@/api/generated/types'
import type { FormatContext } from '@/i18n/context'
import { commodityView } from '@/i18n/format/commodity'
import { formatPrice } from '@/i18n/format/money'
import { msg, type MessageKey } from '@/i18n/msg'

/** "VWCE · Vanguard FTSE All-World"; in expert mode a security carries its namespace. */
export function commodityTitle(c: CommodityDto, expert: boolean): string {
  const symbol = expert && !c.is_currency ? `${c.namespace}:${c.symbol}` : c.symbol
  return `${symbol} · ${c.name}`
}

/** What "1 unit" of a commodity is called in a price. */
function unit(c: CommodityDto): string {
  return c.symbol
}

/** A price as recorded (NFR-I18N 3.4): "1 VWCE = 95.2 EUR", "1 EUR = 1.087 USD". */
export function priceText(
  p: { commodity: CommodityDto; currency: CommodityDto; value: DecimalText },
  ctx: FormatContext,
): string {
  return `1 ${unit(p.commodity)} = ${formatPrice(p.value, commodityView(p.currency), ctx)}`
}

const SOURCE_LABELS = {
  user: msg('prices.source.user'),
  transaction: msg('prices.source.transaction'),
  import: msg('prices.source.import'),
  online: msg('prices.source.online'),
} as const satisfies Record<PriceSourceDto, MessageKey>

export function sourceLabel(s: PriceSourceDto): MessageKey {
  return SOURCE_LABELS[s]
}

export type RowAction = 'edit' | 'delete' | 'goToTransaction' | 'history'

/** The actions a price offers (FEAT-PRICES 4.3). */
export function rowActions(row: PriceListRowDto): RowAction[] {
  switch (row.price.source) {
    case 'user':
    case 'import':
      return ['edit', 'delete', 'history']
    case 'online':
      return ['delete', 'history']
    case 'transaction':
      return ['goToTransaction', 'history']
  }
}

/** The price dialog's fields; null while empty, or while the typed price isn't one. */
export interface PriceFields {
  commodity: string | null
  currency: string | null
  date: DateText | null
  price: DecimalText | null
}

/**
 * The dialog's checks before it asks the core (FEAT-PRICES 5; the core's are authoritative):
 * the message for each field that fails, none when the price can be sent.
 */
export function priceErrors(
  f: PriceFields,
  today: DateText,
): Partial<Record<keyof PriceFields, MessageKey>> {
  const e: Partial<Record<keyof PriceFields, MessageKey>> = {}
  if (f.commodity === null) e.commodity = msg('prices.dialog.commodity_required')
  else if (f.commodity === f.currency) e.currency = msg('error.price.same_commodity')
  if (f.price === null) e.price = msg('prices.invalid')
  if (f.date === null) e.date = msg('prices.dialog.date_required')
  else if (f.date > today) e.date = msg('prices.future')
  return e
}

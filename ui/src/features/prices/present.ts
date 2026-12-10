import type {
  CommodityDto,
  DecimalText,
  PriceListRowDto,
  PriceSourceDto,
} from '@/api/generated/types'
import type { FormatContext } from '@/i18n/context'
import { commodityView } from '@/i18n/format/commodity'
import { formatPrice } from '@/i18n/format/money'
import { msg, type MessageKey } from '@/i18n/msg'
import { parseAmount } from '@/i18n/parse/amount'
import { separatorsFor } from '@/i18n/parse/separators'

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

export type NewPrice = { kind: 'empty' } | { kind: 'invalid' } | { kind: 'ok'; value: DecimalText }

/** A price has up to 28 significant digits (DOM-PRICE rule 1); its scale isn't the currency's. */
const PRICE_SCALE = 28

/** Removes the trailing zeros `parseAmount` pads to its scale. */
function trimZeros(value: DecimalText): DecimalText {
  if (!value.includes('.')) return value
  return value.replace(/0+$/, '').replace(/\.$/, '')
}

/** Keeps the decimals the user typed ("98.50" stays 98.50, not 98.5): prices show their digits. */
function withTypedDecimals(value: DecimalText, text: string, formats: string): DecimalText {
  if (!/^[\d\s.,'’-]+$/.test(text)) return value
  const at = text.lastIndexOf(separatorsFor(formats).decimal)
  const typed = at < 0 ? 0 : text.slice(at + 1).replace(/\D/g, '').length
  const have = value.split('.')[1]?.length ?? 0
  if (typed <= have) return value
  return `${value.includes('.') ? value : `${value}.`}${'0'.repeat(typed - have)}`
}

/**
 * The live check of a typed price (P8): locale parsing, then greater than zero. The core stays
 * authoritative (FEAT-PRICES 3.6).
 */
export function parseNewPrice(text: string, ctx: Pick<FormatContext, 'formats'>): NewPrice {
  if (text.trim() === '') return { kind: 'empty' }
  const p = parseAmount(
    text,
    ctx.formats,
    { kind: 'currency', code: 'XXX', scale: PRICE_SCALE },
    [],
  )
  if (!p.ok) return { kind: 'invalid' }
  const value = withTypedDecimals(trimZeros(p.value), text, ctx.formats)
  if (value.startsWith('-') || !/[1-9]/.test(value)) return { kind: 'invalid' }
  return { kind: 'ok', value }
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

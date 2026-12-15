import type { DecimalText } from '@/api/generated/types'
import type { CommodityView } from '../format/commodity'
import { parseAmount } from './amount'
import { separatorsFor } from './separators'

/** A typed price or rate (UX-DESIGN-SYSTEM `KAmountInput` in price mode, DOM-PRICE rule 1). */
export type PriceParse =
  | { ok: true; value: DecimalText; rounded: boolean; expression: boolean }
  | { ok: false; error: 'invalid' | 'not_positive' | 'division_by_zero' | 'too_large' }

/** A price has up to 28 significant digits (DOM-PRICE rule 1); its scale isn't the currency's. */
const PRICE_SCALE = 28

/** Removes the trailing zeros `parseAmount` pads to its scale. */
function trimZeros(value: DecimalText): DecimalText {
  if (!value.includes('.')) return value
  return value.replace(/0+$/, '').replace(/\.$/, '')
}

/** Keeps the decimals the user typed ("98.50" stays 98.50, not 98.5): prices show their digits. */
function withTypedDecimals(value: DecimalText, text: string, locale: string): DecimalText {
  if (!/^[\d\s.,'’-]+$/.test(text)) return value
  const at = text.lastIndexOf(separatorsFor(locale).decimal)
  const typed = at < 0 ? 0 : text.slice(at + 1).replace(/\D/g, '').length
  const have = value.split('.')[1]?.length ?? 0
  if (typed <= have) return value
  return `${value.includes('.') ? value : `${value}.`}${'0'.repeat(typed - have)}`
}

/**
 * Parses a price in `currency` (its code may be typed as a marker): locale input as for amounts
 * (NFR-I18N 4), not bound to the currency's scale, keeping the decimals typed, and greater than
 * zero. The core stays authoritative (P6).
 */
export function parsePrice(text: string, locale: string, currency: CommodityView): PriceParse {
  const p = parseAmount(text, locale, { ...currency, scale: PRICE_SCALE })
  // More than 28 decimals is more digits than a price has (DOM-PRICE rule 1).
  if (!p.ok) return { ok: false, error: p.error === 'too_many_decimals' ? 'too_large' : p.error }
  const value = p.expression
    ? trimZeros(p.value)
    : withTypedDecimals(trimZeros(p.value), text, locale)
  if (value.startsWith('-') || !/[1-9]/.test(value)) return { ok: false, error: 'not_positive' }
  return { ...p, value }
}

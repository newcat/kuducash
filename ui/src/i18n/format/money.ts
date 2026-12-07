import type { DecimalText } from '@/api/generated/types'
import type { FormatContext } from '../context'
import { exact, numberFormat } from './cache'
import type { CommodityView } from './commodity'
import { formatDecimal, joinParts } from './number'

export type SignStyle = 'auto' | 'always' | 'never'

const signDisplay = (sign: SignStyle) => (sign === 'always' ? 'exceptZero' : 'negative')

export function absolute(value: DecimalText): DecimalText {
  return value.startsWith('-') ? value.slice(1) : value
}

/** An amount at its commodity's scale with its marker (NFR-I18N 3). */
export function formatMoney(
  value: DecimalText,
  commodity: CommodityView,
  ctx: FormatContext,
  opts: { sign?: SignStyle; expert?: boolean } = {},
): string {
  const sign = opts.sign ?? 'auto'
  const v = sign === 'never' ? absolute(value) : value
  if (commodity.kind === 'security') {
    const unit = opts.expert ? `${commodity.namespace}:${commodity.symbol}` : commodity.symbol
    return `${formatDecimal(v, ctx.formats, commodity.scale, signDisplay(sign))} ${unit}`
  }
  const f = numberFormat(ctx.formats, {
    style: 'currency',
    currency: commodity.code,
    currencyDisplay: commodity.code === ctx.defaultCurrency ? 'narrowSymbol' : 'code',
    minimumFractionDigits: commodity.scale,
    maximumFractionDigits: commodity.scale,
    signDisplay: signDisplay(sign),
  })
  return joinParts(f.formatToParts(exact(v)))
}

/** The marker formatMoney would show: symbol, ISO code or security symbol (NFR-I18N 3.2). */
export function commodityMarker(
  commodity: CommodityView,
  ctx: FormatContext,
  expert = false,
): string {
  if (commodity.kind === 'security') {
    return expert ? `${commodity.namespace}:${commodity.symbol}` : commodity.symbol
  }
  const parts = numberFormat(ctx.formats, {
    style: 'currency',
    currency: commodity.code,
    currencyDisplay: commodity.code === ctx.defaultCurrency ? 'narrowSymbol' : 'code',
  }).formatToParts(0)
  return parts.find((p) => p.type === 'currency')?.value ?? commodity.code
}

/** Positive means not negative and not zero, decided on the string (no float). */
export function isPositive(value: DecimalText): boolean {
  return !value.startsWith('-') && /[1-9]/.test(value)
}

/**
 * A price per unit (NFR-I18N 3.4): all its stored digits, then the currency's code, e.g.
 * "200 EUR" or "98.4100 EUR".
 */
export function formatPrice(
  value: DecimalText,
  currency: CommodityView,
  ctx: FormatContext,
): string {
  const digits = value.split('.')[1]?.length ?? 0
  const unit = currency.kind === 'currency' ? currency.code : currency.symbol
  return `${formatDecimal(value, ctx.formats, digits)} ${unit}`
}

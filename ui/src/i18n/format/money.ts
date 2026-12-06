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

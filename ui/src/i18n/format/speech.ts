import type { DecimalText } from '@/api/generated/types'
import type { FormatContext, Translate } from '../context'
import { numberFormat } from './cache'
import type { CommodityView } from './commodity'
import { absolute, type SignStyle } from './money'
import { formatDecimal } from './number'

/** The CLDR currency name in the plural form for `major` (M5 plan, decision 10). */
function currencyName(code: string, major: DecimalText, language: string): string {
  const parts = numberFormat(language, {
    style: 'currency',
    currency: code,
    currencyDisplay: 'name',
    minimumFractionDigits: 0,
    maximumFractionDigits: 0,
  }).formatToParts(major as `${number}`)
  return parts.find((p) => p.type === 'currency')?.value ?? code
}

const isZero = (digits: string) => /^0*$/.test(digits)

/** Screen-reader text for an amount, in the UI language (NFR-I18N 6). */
export function amountSpeech(
  value: DecimalText,
  commodity: CommodityView,
  ctx: FormatContext,
  t: Translate,
  opts: { sign?: SignStyle } = {},
): string {
  const style = opts.sign ?? 'auto'
  const abs = absolute(value)
  const [major = '0', minor = ''] = abs.split('.')
  const zero = isZero(major) && isZero(minor)
  let sign = ''
  if (style !== 'never' && !zero) {
    if (value.startsWith('-')) sign = t('amount.sign.minus')
    else if (style === 'always') sign = t('amount.sign.plus')
  }
  const lang = ctx.language
  if (commodity.kind === 'security') {
    const number = formatDecimal(abs, lang, commodity.scale)
    return t('amount.speech.security', { sign, number, symbol: commodity.symbol })
  }
  const unit = currencyName(commodity.code, major, lang)
  if ((commodity.scale === 1 || commodity.scale === 2) && !isZero(minor)) {
    return t('amount.speech.minor', {
      sign,
      major: formatDecimal(major, lang, 0),
      unit,
      minor: formatDecimal(minor, lang, 0),
    })
  }
  const scale = commodity.scale === 1 || commodity.scale === 2 ? 0 : commodity.scale
  const number = formatDecimal(scale === 0 ? major : abs, lang, scale)
  return t('amount.speech.whole', { sign, number, unit })
}

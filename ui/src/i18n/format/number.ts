import type { DecimalText } from '@/api/generated/types'
import { exact, numberFormat } from './cache'

export const MINUS = '−'

/** Replaces a hyphen-minus from CLDR with U+2212; locales with their own minus keep it (2.3). */
export function joinParts(parts: Intl.NumberFormatPart[]): string {
  return parts.map((p) => (p.type === 'minusSign' && p.value === '-' ? MINUS : p.value)).join('')
}

/**
 * The exact decimal at `scale` places in the locale's format. The string goes to Intl
 * unchanged, so no digit passes through a float (NFR-I18N 2.2).
 */
export function formatDecimal(
  value: DecimalText,
  locale: string,
  scale: number,
  signDisplay: 'negative' | 'exceptZero' = 'negative',
): string {
  const f = numberFormat(locale, {
    minimumFractionDigits: scale,
    maximumFractionDigits: scale,
    signDisplay,
  })
  return joinParts(f.formatToParts(exact(value)))
}

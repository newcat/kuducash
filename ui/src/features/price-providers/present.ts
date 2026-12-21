import type { PriceProviderRowDto } from '@/api/generated/types'
import type { MessageKey } from '@/i18n/msg'

/** A translator that picks the plural branch for `plural` (vue-i18n's `t(key, params, n)`). */
export type Translate = (key: MessageKey, params: Record<string, string>, plural: number) => string

type Uses = Pick<PriceProviderRowDto, 'securities' | 'currencies'>

/** "3 securities", "1 currency", both joined with "and", or "Not used" (FEAT-PRICE-PROVIDERS 2.2). */
export function usedByText(uses: Uses, t: Translate): string {
  const { securities, currencies } = uses
  const parts: string[] = []
  const s =
    securities > 0
      ? t('price_providers.used.securities', { count: String(securities) }, securities)
      : null
  const c =
    currencies > 0
      ? t('price_providers.used.currencies', { count: String(currencies) }, currencies)
      : null
  if (s !== null) parts.push(s)
  if (c !== null) parts.push(c)
  if (s !== null && c !== null)
    return t('price_providers.used.both', { securities: s, currencies: c }, 1)
  return parts[0] ?? t('price_providers.used.none', {}, 1)
}

/**
 * The delete confirmation (FEAT-PRICE-PROVIDERS 2.4): its title, and what happens to the
 * users. With no users the sentence about them is left out.
 */
export function deleteMessage(
  name: string,
  securities: number,
  currencies: number,
  t: Translate,
): { title: string; consequence: string } {
  const title = t('price_providers.delete.title', { name }, 1)
  const total = securities + currencies
  if (total === 0) return { title, consequence: t('price_providers.delete.consequence', {}, 1) }
  const used = usedByText({ securities, currencies }, t)
  return { title, consequence: t('price_providers.delete.consequence_used', { used }, total) }
}

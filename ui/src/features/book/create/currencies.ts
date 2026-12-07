import currencies from '@/api/generated/currencies.json'
import type { ComboOption } from '@/design-system/components/menu'

/**
 * The core's ISO 4217 currencies as "EUR — Euro" in the UI language, sorted by name
 * (FEAT-BOOK-CREATE 2, Main currency).
 */
export function currencyOptions(language: string): ComboOption<string>[] {
  const names = new Intl.DisplayNames(language, { type: 'currency' })
  const collator = new Intl.Collator(language)
  return currencies
    .map((c) => ({ code: c.code, name: names.of(c.code) ?? c.code }))
    .sort((a, b) => collator.compare(a.name, b.name) || collator.compare(a.code, b.code))
    .map(({ code, name }) => ({ value: code, label: name === code ? code : `${code} — ${name}` }))
}

/** A locale's number symbols from CLDR (NFR-I18N 2.1, 4.3–4.5). */
export interface Separators {
  decimal: string
  group: string
  /** Every character accepted as the group separator. */
  groupAlt: readonly string[]
  /** Size of the last group before the decimal separator. */
  primary: number
  /** Size of the groups before that (2 in hi-IN). */
  secondary: number
  /** The locale's digits 0–9. */
  digits: readonly string[]
}

export const SPACES = [' ', ' ', ' ', ' ']
/** de-CH: CLDR gives U+0027, people type U+2019 too (M5 plan, decision 11). */
const APOSTROPHES = ["'", '’']

const cache = new Map<string, Separators>()

export function separatorsFor(locale: string): Separators {
  const cached = cache.get(locale)
  if (cached) return cached
  const parts = new Intl.NumberFormat(locale, { useGrouping: 'always' }).formatToParts(123456789.5)
  const decimal = parts.find((p) => p.type === 'decimal')?.value ?? '.'
  const group = parts.find((p) => p.type === 'group')?.value ?? ','
  const integers = parts.filter((p) => p.type === 'integer').map((p) => p.value.length)
  const primary = integers.at(-1) ?? 3
  const secondary = integers.length > 2 ? (integers.at(-2) ?? primary) : primary
  const plain = new Intl.NumberFormat(locale, { useGrouping: false })
  const digits = Array.from({ length: 10 }, (_, i) => plain.format(i))
  let groupAlt = [group]
  if (APOSTROPHES.includes(group)) groupAlt = APOSTROPHES
  else if (SPACES.includes(group)) groupAlt = SPACES
  const result = { decimal, group, groupAlt, primary, secondary, digits }
  cache.set(locale, result)
  return result
}

/** Choosing the UI language and the Formats locale (NFR-I18N 1). */

export type UiLanguage = 'en' | 'de'
export const SHIPPED: readonly UiLanguage[] = ['en', 'de']

function isShipped(tag: string): tag is UiLanguage {
  return (SHIPPED as readonly string[]).includes(tag)
}

/** The first preferred language that ships, by language subtag; otherwise English (1.3). */
export function resolveLanguage(
  pref: UiLanguage | 'system',
  preferred: readonly string[],
): UiLanguage {
  if (pref !== 'system') return pref
  for (const tag of preferred) {
    const lang = tag.split('-')[0]?.toLowerCase() ?? ''
    if (isShipped(lang)) return lang
  }
  return 'en'
}

/** Whether the platform's CLDR data supports the locale. */
export function isSupportedLocale(tag: string): boolean {
  try {
    return Intl.NumberFormat.supportedLocalesOf([tag]).length > 0
  } catch {
    return false
  }
}

/** The first preferred locale the platform supports; otherwise en-US (1.3). */
export function resolveFormats(pref: string, preferred: readonly string[]): string {
  if (pref !== 'system' && isSupportedLocale(pref)) return pref
  for (const tag of preferred) {
    if (isSupportedLocale(tag)) return Intl.getCanonicalLocales(tag)[0] ?? tag
  }
  return 'en-US'
}

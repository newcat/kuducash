import { createI18n } from 'vue-i18n'
import de from './locales/de.json'
import en from './locales/en.json'
import type { UiLanguage } from './locale'

export type { UiLanguage } from './locale'
export type MessageSchema = typeof en

const messages: Record<UiLanguage, MessageSchema> = { en, de }

/** vue-i18n in Composition mode; JIT message compilation needs no eval (CSP). */
export function createKuduCashI18n(language: UiLanguage) {
  return createI18n({
    legacy: false,
    locale: language,
    fallbackLocale: 'en',
    messages,
    missingWarn: import.meta.env.DEV,
    fallbackWarn: false,
  })
}

export type KuduCashI18n = ReturnType<typeof createKuduCashI18n>

/** Switches the UI language and the document's `lang` (NFR-I18N 7.9). */
export function setLanguage(i18n: KuduCashI18n, language: UiLanguage): void {
  i18n.global.locale.value = language
  document.documentElement.lang = language
}

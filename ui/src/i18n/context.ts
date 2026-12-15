import { computed, inject, type InjectionKey, type Ref } from 'vue'
import type { Prefs } from '@/stores/prefs'
import type { UiLanguage } from './locale'

/** Everything a formatter needs (NFR-I18N 1–3). */
export interface FormatContext {
  language: UiLanguage
  formats: string
  dateFormat: 'region' | 'iso'
  firstDay: 'region' | 'monday' | 'sunday'
  /** ISO code of the book's default currency (DOM-BOOK rule 2), shown with its symbol. */
  defaultCurrency: string | null
}

/** A catalog lookup: `t` of vue-i18n, narrowed. */
export type Translate = (
  key: string,
  params?: Record<string, string>,
  /** The count that picks the plural form of a `a | b` message. */
  plural?: number,
) => string

export const formatKey: InjectionKey<Ref<FormatContext>> = Symbol('kuducash-format')

const FALLBACK: FormatContext = {
  language: 'en',
  formats: 'en-US',
  dateFormat: 'region',
  firstDay: 'region',
  defaultCurrency: null,
}

export function useFormat(): Ref<FormatContext> {
  return inject(
    formatKey,
    computed(() => FALLBACK),
    true,
  )
}

export function formatContextFrom(
  prefs: Prefs,
  language: UiLanguage,
  formats: string,
  defaultCurrency: string | null,
): FormatContext {
  return {
    language,
    formats,
    dateFormat: prefs.dateFormat,
    firstDay: prefs.firstDay,
    defaultCurrency,
  }
}

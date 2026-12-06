import { defineStore } from 'pinia'
import { resolveFormats, resolveLanguage, SHIPPED, type UiLanguage } from '@/i18n/locale'

/** App preferences (DOM-BOOK rule 4; UX-APP-SHELL 12), stored on this device. */
export interface Prefs {
  theme: 'system' | 'light' | 'dark'
  density: 'comfortable' | 'compact'
  expert: boolean
  language: UiLanguage | 'system'
  formats: string
  dateFormat: 'region' | 'iso'
  firstDay: 'region' | 'monday' | 'sunday'
  singleKeyShortcuts: boolean
  showHidden: boolean
  sidebarWidth: number
  lockAfterMinutes: 0 | 5 | 15 | 30 | 60
}

export const PREFS_KEY = 'ocash.prefs.v1'

export const DEFAULT_PREFS: Readonly<Prefs> = Object.freeze({
  theme: 'system',
  density: 'comfortable',
  expert: false,
  language: 'system',
  formats: 'system',
  dateFormat: 'region',
  firstDay: 'region',
  singleKeyShortcuts: true,
  showHidden: false,
  sidebarWidth: 260,
  lockAfterMinutes: 0,
})

const oneOf =
  <T>(values: readonly T[]) =>
  (v: unknown): v is T =>
    values.includes(v as T)

const valid: { [K in keyof Prefs]: (v: unknown) => v is Prefs[K] } = {
  theme: oneOf(['system', 'light', 'dark'] as const),
  density: oneOf(['comfortable', 'compact'] as const),
  expert: (v): v is boolean => typeof v === 'boolean',
  language: oneOf(['system', ...SHIPPED] as const),
  formats: (v): v is string => typeof v === 'string' && v.length > 0 && v.length < 40,
  dateFormat: oneOf(['region', 'iso'] as const),
  firstDay: oneOf(['region', 'monday', 'sunday'] as const),
  singleKeyShortcuts: (v): v is boolean => typeof v === 'boolean',
  showHidden: (v): v is boolean => typeof v === 'boolean',
  sidebarWidth: (v): v is number => typeof v === 'number' && v >= 200 && v <= 400,
  lockAfterMinutes: oneOf([0, 5, 15, 30, 60] as const),
}

/** Stored preferences; anything missing or invalid falls back per field. */
export function loadPrefs(raw: string | null): Prefs {
  const prefs: Prefs = { ...DEFAULT_PREFS }
  let parsed: unknown
  try {
    parsed = raw === null ? null : JSON.parse(raw)
  } catch {
    return prefs
  }
  if (typeof parsed !== 'object' || parsed === null || Array.isArray(parsed)) return prefs
  const stored = parsed as Record<string, unknown>
  for (const key of Object.keys(valid) as (keyof Prefs)[]) {
    const value = stored[key]
    if (valid[key](value)) (prefs as Record<keyof Prefs, unknown>)[key] = value
  }
  return prefs
}

function readStorage(): string | null {
  try {
    return localStorage.getItem(PREFS_KEY)
  } catch {
    return null
  }
}

function defaultPreferred(): readonly string[] {
  if (typeof navigator === 'undefined') return ['en-US']
  return navigator.languages.length > 0 ? navigator.languages : [navigator.language]
}

export const usePrefsStore = defineStore('prefs', {
  state: () => ({
    prefs: loadPrefs(readStorage()),
    /** The platform's preferred locales (Platform.preferredLocales). */
    preferred: defaultPreferred(),
  }),
  getters: {
    language: (s): UiLanguage => resolveLanguage(s.prefs.language, s.preferred),
    formats: (s): string => resolveFormats(s.prefs.formats, s.preferred),
  },
  actions: {
    set<K extends keyof Prefs>(key: K, value: Prefs[K]) {
      this.prefs[key] = value
      try {
        localStorage.setItem(PREFS_KEY, JSON.stringify(this.prefs))
      } catch {
        // Storage can be unavailable (private mode); the preference still applies now.
      }
    },
  },
})

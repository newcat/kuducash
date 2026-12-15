import { defineStore } from 'pinia'
import { nextTick, watch } from 'vue'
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
  /** The period of the sidebar's category totals (FEAT-ACCOUNTS 3.4). */
  categoryTotals: 'this_month' | 'this_year' | 'none'
  sidebarWidth: number
  lockAfterMinutes: 0 | 5 | 15 | 30 | 60
  /** The register's order on this device (FEAT-REGISTER 2.2). */
  registerOrder: 'newest_first' | 'oldest_first'
  /** "Include sub-accounts" per account id (FEAT-REGISTER 8.1). */
  includeSubaccounts: Readonly<Record<string, boolean>>
  /** Fill a new entry from an earlier one with the same description (FEAT-REGISTER 6.3). */
  quickFill: boolean
  /** Expert mode expands every row that can expand (FEAT-REGISTER 2.7). */
  showAllSplits: boolean
  /** Update prices also lists what isn't held (FEAT-PRICES 3.8). */
  showAllPrices: boolean
  /** Reports as a chart or as a table, for all reports (FEAT-REPORTS-BASIC 8.1). */
  reportView: 'chart' | 'table'
}

/** Remembered "Include sub-accounts" choices kept at most; the oldest go first. */
const MAX_INCLUDE_ENTRIES = 500

export const PREFS_KEY = 'kuducash.prefs.v1'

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
  categoryTotals: 'this_month',
  sidebarWidth: 260,
  lockAfterMinutes: 0,
  registerOrder: 'newest_first',
  includeSubaccounts: Object.freeze({}),
  quickFill: true,
  showAllSplits: true,
  showAllPrices: false,
  reportView: 'chart',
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
  categoryTotals: oneOf(['this_month', 'this_year', 'none'] as const),
  sidebarWidth: (v): v is number => typeof v === 'number' && v >= 200 && v <= 400,
  lockAfterMinutes: oneOf([0, 5, 15, 30, 60] as const),
  registerOrder: oneOf(['newest_first', 'oldest_first'] as const),
  quickFill: (v): v is boolean => typeof v === 'boolean',
  showAllSplits: (v): v is boolean => typeof v === 'boolean',
  showAllPrices: (v): v is boolean => typeof v === 'boolean',
  reportView: oneOf(['chart', 'table'] as const),
  includeSubaccounts: (v): v is Record<string, boolean> =>
    typeof v === 'object' &&
    v !== null &&
    !Array.isArray(v) &&
    Object.values(v).every((b) => typeof b === 'boolean'),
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
  const included = Object.entries(prefs.includeSubaccounts)
  if (included.length > MAX_INCLUDE_ENTRIES) {
    prefs.includeSubaccounts = Object.fromEntries(included.slice(-MAX_INCLUDE_ENTRIES))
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
    /** Whether the OS asks for a dark theme; kept current by installPrefsEffects. */
    osDark: false,
  }),
  getters: {
    effectiveTheme: (s): 'light' | 'dark' =>
      s.prefs.theme === 'system' ? (s.osDark ? 'dark' : 'light') : s.prefs.theme,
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
    /** Takes preferences another tab stored. */
    reload(raw: string | null) {
      this.prefs = loadPrefs(raw)
    },
  },
})

const DARK_QUERY = '(prefers-color-scheme: dark)'

/**
 * Applies theme and density to `<html>` and keeps them current: the OS theme while the
 * preference is "system", and preferences changed in other tabs. Returns the cleanup.
 */
export function installPrefsEffects(store: ReturnType<typeof usePrefsStore>): () => void {
  const root = document.documentElement
  const media = typeof window.matchMedia === 'function' ? window.matchMedia(DARK_QUERY) : null
  store.osDark = media?.matches ?? false
  const onMedia = (e: MediaQueryListEvent) => {
    store.osDark = e.matches
  }
  media?.addEventListener('change', onMedia)

  const stopTheme = watch(
    () => store.effectiveTheme,
    (theme) => {
      root.dataset.theme = theme
    },
    { immediate: true, flush: 'sync' },
  )
  // A density switch changes every row height: keep focus and the main area's scroll
  // position where they were (UX-DESIGN-SYSTEM 6.1).
  const stopDensity = watch(
    () => store.prefs.density,
    (density, previous) => {
      if (previous === undefined) {
        root.dataset.density = density
        return
      }
      const focused = document.activeElement
      const main = document.querySelector<HTMLElement>('main')
      const top = main?.scrollTop ?? 0
      root.dataset.density = density
      void nextTick(() => {
        if (main) main.scrollTop = top
        if (
          focused instanceof HTMLElement &&
          focused !== document.activeElement &&
          focused.isConnected
        )
          focused.focus()
      })
    },
    { immediate: true, flush: 'sync' },
  )
  const onStorage = (e: StorageEvent) => {
    if (e.key === PREFS_KEY) store.reload(e.newValue)
  }
  window.addEventListener('storage', onStorage)
  return () => {
    stopTheme()
    stopDensity()
    media?.removeEventListener('change', onMedia)
    window.removeEventListener('storage', onStorage)
  }
}

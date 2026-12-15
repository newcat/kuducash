import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it } from 'vitest'
import { DEFAULT_PREFS, loadPrefs, PREFS_KEY, usePrefsStore } from './prefs'

describe('preferences core', () => {
  beforeEach(() => {
    localStorage.clear()
    setActivePinia(createPinia())
  })

  it('UX-PRINCIPLES-AC6: a fresh install has plain mode, comfortable density and the OS theme', () => {
    expect(loadPrefs(null)).toMatchObject({
      expert: false,
      density: 'comfortable',
      theme: 'system',
    })
    expect(loadPrefs(null)).toEqual(DEFAULT_PREFS)
  })

  it('Review focus 5: corrupted prefs fall back per field', () => {
    expect(loadPrefs('{not json')).toEqual(DEFAULT_PREFS)
    expect(loadPrefs('[1,2]')).toEqual(DEFAULT_PREFS)
    expect(loadPrefs('{"theme":"neon","density":"compact","sidebarWidth":9000}')).toMatchObject({
      theme: 'system',
      density: 'compact',
      sidebarWidth: 260,
    })
  })

  it('quickFill defaults to on and falls back when invalid (FEAT-REGISTER 6.3)', () => {
    expect(loadPrefs(null).quickFill).toBe(true)
    expect(loadPrefs('{"quickFill":false}').quickFill).toBe(false)
    expect(loadPrefs('{"quickFill":"no"}').quickFill).toBe(true)
  })

  it('registerOrder and includeSubaccounts fall back when invalid', () => {
    expect(loadPrefs(null)).toMatchObject({ registerOrder: 'newest_first', includeSubaccounts: {} })
    expect(
      loadPrefs('{"registerOrder":"oldest_first","includeSubaccounts":{"a":true,"b":false}}'),
    ).toMatchObject({ registerOrder: 'oldest_first', includeSubaccounts: { a: true, b: false } })
    expect(
      loadPrefs('{"registerOrder":"sideways","includeSubaccounts":{"a":"yes"}}'),
    ).toMatchObject({ registerOrder: 'newest_first', includeSubaccounts: {} })
    expect(loadPrefs('{"includeSubaccounts":[true]}').includeSubaccounts).toEqual({})
  })

  it('set() persists to kuducash.prefs.v1', () => {
    const store = usePrefsStore()
    store.set('density', 'compact')
    expect(store.prefs.density).toBe('compact')
    expect(JSON.parse(localStorage.getItem(PREFS_KEY) ?? '{}')).toMatchObject({
      density: 'compact',
    })
  })

  it('resolves language and formats from the preferred locales', () => {
    const store = usePrefsStore()
    store.preferred = ['de-AT']
    expect(store.language).toBe('de')
    expect(store.formats).toBe('de-AT')
    store.set('language', 'en')
    expect(store.language).toBe('en')
  })
})

import { createPinia, setActivePinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { stubColorScheme } from '@/test/media'
import { installPrefsEffects, PREFS_KEY, usePrefsStore } from './prefs'

describe('preference effects', () => {
  let stop: () => void = () => undefined
  let media: ReturnType<typeof stubColorScheme>
  beforeEach(() => {
    localStorage.clear()
    setActivePinia(createPinia())
    media = stubColorScheme(true)
  })
  afterEach(() => {
    stop()
    media.restore()
  })

  it('UX-DESIGN-SYSTEM-AC4: system theme follows the OS live', async () => {
    const prefs = usePrefsStore()
    stop = installPrefsEffects(prefs)
    expect(document.documentElement.dataset.theme).toBe('dark')
    expect(prefs.effectiveTheme).toBe('dark')
    media.set(false)
    await Promise.resolve()
    expect(document.documentElement.dataset.theme).toBe('light')
    // An explicit theme ignores the OS.
    prefs.set('theme', 'dark')
    await Promise.resolve()
    media.set(false)
    expect(document.documentElement.dataset.theme).toBe('dark')
  })

  it('applies density at once and follows other tabs', async () => {
    const prefs = usePrefsStore()
    stop = installPrefsEffects(prefs)
    expect(document.documentElement.dataset.density).toBe('comfortable')
    prefs.set('density', 'compact')
    await Promise.resolve()
    expect(document.documentElement.dataset.density).toBe('compact')
    const value = JSON.stringify({ ...prefs.prefs, density: 'comfortable', theme: 'light' })
    window.dispatchEvent(new StorageEvent('storage', { key: PREFS_KEY, newValue: value }))
    await Promise.resolve()
    expect(prefs.prefs.density).toBe('comfortable')
    expect(document.documentElement.dataset.theme).toBe('light')
  })

  it('the returned function removes the listeners', () => {
    stop = installPrefsEffects(usePrefsStore())
    expect(media.listeners()).toBe(1)
    stop()
    expect(media.listeners()).toBe(0)
  })
})

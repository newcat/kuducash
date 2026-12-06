/** A controllable `prefers-color-scheme: dark` media query for jsdom. */
export function stubColorScheme(dark: boolean) {
  const listeners = new Set<(e: MediaQueryListEvent) => void>()
  const mql = {
    get matches() {
      return state.dark
    },
    media: '(prefers-color-scheme: dark)',
    addEventListener: (_: string, l: (e: MediaQueryListEvent) => void) => listeners.add(l),
    removeEventListener: (_: string, l: (e: MediaQueryListEvent) => void) => listeners.delete(l),
  }
  const state = { dark }
  // Restored as it was, unbound: jsdom has no matchMedia of its own.
  const original = Object.getOwnPropertyDescriptor(window, 'matchMedia')
  window.matchMedia = ((q: string) =>
    q.includes('prefers-color-scheme: dark')
      ? mql
      : {
          matches: false,
          media: q,
          addEventListener() {},
          removeEventListener() {},
        }) as unknown as typeof window.matchMedia
  return {
    set(next: boolean) {
      state.dark = next
      for (const l of listeners) l({ matches: next } as MediaQueryListEvent)
    },
    listeners: () => listeners.size,
    restore() {
      if (original) Object.defineProperty(window, 'matchMedia', original)
      else delete (window as { matchMedia?: unknown }).matchMedia
    },
  }
}

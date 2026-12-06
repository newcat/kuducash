import { inject, type InjectionKey } from 'vue'

/** Desktop-only capabilities, with web fallbacks (CLAUDE.md §5.2). */
export interface Platform {
  readonly mode: 'desktop' | 'web'
  readonly isMac: boolean
  preferredLocales(): readonly string[]
  setWindowTitle(title: string): void
  /** The handler returns whether the window may close. Returns an unsubscribe function. */
  onCloseRequested(handler: () => Promise<boolean>): () => void
  zoom(step: 'in' | 'out' | 'reset'): void
}

export const platformKey: InjectionKey<Platform> = Symbol('ocash-platform')

export function usePlatform(): Platform {
  const p = inject(platformKey)
  if (!p) throw new Error('no Platform provided')
  return p
}

export function detectMac(): boolean {
  return typeof navigator !== 'undefined' && /Mac|iPhone|iPad/.test(navigator.userAgent)
}

export function navigatorLocales(): readonly string[] {
  if (typeof navigator === 'undefined') return ['en-US']
  return navigator.languages.length > 0 ? navigator.languages : [navigator.language]
}

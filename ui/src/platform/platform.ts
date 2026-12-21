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
  /** Closes this window without asking again (desktop); the caller asks about drafts first. */
  closeWindow(): void
  /** A native folder chooser starting in `current`; null when cancelled (desktop). */
  chooseFolder(current: string): Promise<string | null>
  /** A native open dialog for `.kuducash` files; null when cancelled (desktop). */
  chooseBookFile(): Promise<string | null>
  /** A native open dialog for GnuCash files; null when cancelled (desktop). */
  chooseImportFile(): Promise<string | null>
  /** A native open dialog for bank statements (OFX, QFX, CAMT); null when cancelled (desktop). */
  chooseStatementFile(): Promise<string | null>
  /** Opens the GnuCash import in a new window, at step 2 with `path` if given (desktop). */
  openImportWindow(path: string | null): Promise<void>
  /** Files dropped on the window (desktop); web never calls the handler. */
  onFileDrop(handler: (paths: string[]) => void): () => void
  /** The OS asked this window to open a book (desktop: file association, later launch). */
  onOpenPending(handler: () => void): () => void
  /** Copies a secret: desktop clears it after 60 s ('clears'), the web can't ('manual'). */
  copySecret(text: string): Promise<'clears' | 'manual'>
  /** A plain copy of text that isn't secret; unlike `copySecret`, the clipboard isn't cleared. */
  copyText(text: string): Promise<void>
  /** Saves a text file: desktop asks where, the web downloads it. False when cancelled. */
  saveTextFile(defaultName: string, contents: string): Promise<boolean>
  print(): void
  /** Shows a file in the OS file manager (desktop). */
  showInFolder(path: string): void
}

export const platformKey: InjectionKey<Platform> = Symbol('kuducash-platform')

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

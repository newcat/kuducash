import { defineStore } from 'pinia'
import { markRaw } from 'vue'
import type { Router } from 'vue-router'
import type { KuduCashClient } from '@/api/client'
import { KuduCashError } from '@/api/errors'
import type { BookInfoDto, FailedAttemptsDto, OpenResultDto } from '@/api/generated/types'

/**
 * The book an unlock or migration screen is about (plan decision 13): a desktop path with
 * its name from the recent list, or a file in the web server's books folder.
 */
export type BookTarget =
  { mode: 'desktop'; path: string; name: string | null } | { mode: 'web'; file: string }

/** The shell's states (UX-APP-SHELL 1). */
export type ShellState =
  | { kind: 'start'; message?: 'not_a_book' }
  | {
      kind: 'unlock'
      target: BookTarget | null
      next: string | null
      /** Why the book locked: a session code, `idle`, `drafts_discarded` or `remembered_failed`. */
      reason: string | null
      /** The desktop keychain holds the key: one-click Unlock (FEAT-UNLOCK 4.2). */
      remembered: boolean
    }
  | { kind: 'migration'; target: BookTarget; backupFileName: string; formatVersion?: number }
  | {
      kind: 'open'
      book: BookInfoDto
      recoveryUnlock?: boolean
      failedAttempts?: FailedAttemptsDto | null
    }
  | { kind: 'fatal'; error: KuduCashError }

/** The last unlocked web file of this tab: a file name, never a secret (plan decision 13). */
export const WEB_BOOK_KEY = 'kuducash.web.book.v1'

export function rememberWebFile(file: string): void {
  try {
    sessionStorage.setItem(WEB_BOOK_KEY, file)
  } catch {
    // Without storage a server restart leads to Start instead of Unlock.
  }
}

export function storedWebFile(): string | null {
  try {
    return sessionStorage.getItem(WEB_BOOK_KEY)
  } catch {
    return null
  }
}

/** Windows narrower than this show the sidebar as a drawer (UX-APP-SHELL 3.5). */
export const NARROW_MAX = 1023

function isFatal(e: KuduCashError): boolean {
  return e.code === 'app.book_closed' || e.code.startsWith('storage.')
}

function deferred(): { promise: Promise<void>; resolve: () => void } {
  let resolve: () => void = () => undefined
  const promise = new Promise<void>((r) => {
    resolve = r
  })
  return markRaw({ promise, resolve })
}

// Kept outside the state: pinia would unwrap the router's refs. attach() sets them.
let deps: { client: KuduCashClient; router: Router } | null = null

const start = (): ShellState => ({ kind: 'start' })

export const useShellStore = defineStore('shell', {
  state: () => ({
    state: start(),
    /** Settles when the first boot has decided the state; route guards wait for it. */
    ready: deferred(),
    booted: false,
    sidebarCollapsed: false,
    drawerOpen: false,
    /** The command palette (Task 13 opens it from the search field and Mod+K). */
    paletteOpen: false,
    /** The palette's initial query: `@` for Go to account (UX-APP-SHELL 7.2). */
    paletteQuery: '',
    /** The shortcut help (UX-APP-SHELL 7.3). */
    helpOpen: false,
    /** ISO code of the open book's default currency, for the format context. */
    defaultCurrency: null as string | null,
    /** The current view's title, set by its view header. */
    viewTitle: null as string | null,
    /** The book this window shows or last showed; unlock screens reuse it after a lock. */
    target: null as BookTarget | null,
    /** An open that failed from a command; the start screen shows it inline (UX-APP-SHELL-AC2). */
    openProblem: null as { path: string; problem: OpenResultDto } | null,
  }),
  actions: {
    attach(client: KuduCashClient, router: Router) {
      deps = { client, router }
    },

    /** Decides the state from the server (plan decision 12). */
    async boot(): Promise<void> {
      if (!deps) throw new Error('shell not attached')
      try {
        const overview = await deps.client.call('book_overview', {}, { background: true })
        const web = deps.client.mode === 'web'
        let file = web ? storedWebFile() : null
        // A tab that didn't unlock the book itself asks which file it is, so a lock can
        // name it (FEAT-UNLOCK 2, DOM-BOOK rule 22).
        if (web && file === null) {
          try {
            const status = await deps.client.call('session_status', {}, { background: true })
            file = status.file_name === '' ? null : status.file_name
          } catch {
            file = null
          }
        }
        this.opened(overview.book, file === null ? undefined : { mode: 'web', file })
      } catch (e) {
        this.sessionLost(KuduCashError.from(e))
      } finally {
        this.booted = true
        this.ready.resolve()
      }
    },

    /** A session error from any call; other errors make the shell fatal only when they're fatal. */
    sessionLost(e: KuduCashError): void {
      // A pending import session (a reload during a web import) has no book either.
      if (e.code === 'session.missing' || e.code === 'session.import_pending') {
        // Already locked: a request that was in flight when the lock cleared the cookie
        // says nothing new, and the unlock screen stays for the same book.
        if (this.state.kind !== 'unlock') this.toStart()
      } else if (e.code === 'session.unknown') {
        // The server restarted (FEAT-UNLOCK-AC14); without a known file there's no book to name.
        const file = storedWebFile()
        if (file === null) this.toStart()
        else this.unlockFor({ mode: 'web', file }, { reason: e.code, next: this.keptNext() })
      } else if (e.isSession) {
        this.unlockFor(this.currentTarget(), { reason: e.code, next: this.keptNext() })
      } else if (isFatal(e) || !this.booted) {
        this.state = { kind: 'fatal', error: markRaw(e) }
      }
    },

    /** The open route to return to after unlocking, or the one kept from an earlier lock. */
    keptNext(): string | null {
      const route = deps?.router.currentRoute.value
      // Already on the unlock screen: keep where the user was going back to.
      const kept = this.state.kind === 'unlock' ? this.state.next : null
      return route?.meta.state === 'open' ? route.fullPath : kept
    },

    currentTarget(): BookTarget | null {
      if (this.state.kind === 'unlock' || this.state.kind === 'migration') return this.state.target
      return this.target
    },

    /** The desktop inactivity lock closed the book (NFR-SECURITY 3.3): unlock the same book. */
    idleLocked(reason: 'idle' | 'drafts_discarded', target: BookTarget | null): void {
      this.unlockFor(target, { reason })
    },

    unlockFor(
      target: BookTarget | null,
      opts: { reason?: string | null; next?: string | null; remembered?: boolean } = {},
    ): void {
      this.target = target
      this.state = {
        kind: 'unlock',
        target,
        next: opts.next ?? null,
        reason: opts.reason ?? null,
        remembered: opts.remembered ?? false,
      }
    },

    migrationFor(target: BookTarget, backupFileName: string, formatVersion?: number): void {
      this.target = target
      this.state = {
        kind: 'migration',
        target,
        backupFileName,
        ...(formatVersion === undefined ? {} : { formatVersion }),
      }
    },

    /** The start screen; this window no longer has a book. */
    toStart(message?: 'not_a_book'): void {
      this.target = null
      this.state = message ? { kind: 'start', message } : { kind: 'start' }
    },

    opened(
      book: BookInfoDto,
      /** Omitted: the book keeps its current target (a boot after an unlock in another tab). */
      target?: BookTarget | null,
      extra: { recoveryUnlock?: boolean; failedAttempts?: FailedAttemptsDto | null } = {},
    ): void {
      if (target !== undefined) this.target = target
      if (this.target?.mode === 'web') rememberWebFile(this.target.file)
      this.state = { kind: 'open', book, ...extra }
    },

    toggleSidebar(): void {
      if (typeof window !== 'undefined' && window.innerWidth <= NARROW_MAX) {
        this.drawerOpen = !this.drawerOpen
      } else {
        this.sidebarCollapsed = !this.sidebarCollapsed
      }
    },
  },
})

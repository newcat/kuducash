import { defineStore } from 'pinia'
import { markRaw } from 'vue'
import type { Router } from 'vue-router'
import type { OcashClient } from '@/api/client'
import { OcashError } from '@/api/errors'
import type { BookInfoDto } from '@/api/generated/types'

/** The shell's states (UX-APP-SHELL 1). */
export type ShellState =
  | { kind: 'start'; reason?: 'idle' }
  | { kind: 'unlock'; next: string | null; reason: string | null }
  | { kind: 'migration' }
  | { kind: 'open'; book: BookInfoDto }
  | { kind: 'fatal'; error: OcashError }

/** Windows narrower than this show the sidebar as a drawer (UX-APP-SHELL 3.5). */
export const NARROW_MAX = 1023

const START_CODES = new Set(['session.missing', 'session.unknown'])

function isFatal(e: OcashError): boolean {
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
let deps: { client: OcashClient; router: Router } | null = null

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
  }),
  actions: {
    attach(client: OcashClient, router: Router) {
      deps = { client, router }
    },

    /** Decides the state from the server (plan decision 12). */
    async boot(): Promise<void> {
      if (!deps) throw new Error('shell not attached')
      try {
        const overview = await deps.client.call('book_overview', {}, { background: true })
        this.opened(overview.book)
      } catch (e) {
        this.sessionLost(OcashError.from(e))
      } finally {
        this.booted = true
        this.ready.resolve()
      }
    },

    /** A session error from any call; other errors make the shell fatal only when they're fatal. */
    sessionLost(e: OcashError): void {
      if (START_CODES.has(e.code)) {
        this.state = { kind: 'start' }
      } else if (e.isSession) {
        const route = deps?.router.currentRoute.value
        // Already on the unlock screen: keep where the user was going back to.
        const kept = this.state.kind === 'unlock' ? this.state.next : null
        const next = route?.meta.state === 'open' ? route.fullPath : kept
        this.state = { kind: 'unlock', next, reason: e.code }
      } else if (isFatal(e) || !this.booted) {
        this.state = { kind: 'fatal', error: markRaw(e) }
      }
    },

    /** The desktop inactivity lock closed the book (NFR-SECURITY 3.3); M6's start screen says so. */
    idleLocked(): void {
      this.state = { kind: 'start', reason: 'idle' }
    },

    opened(book: BookInfoDto): void {
      this.state = { kind: 'open', book }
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

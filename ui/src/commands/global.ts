import type { Router } from 'vue-router'
import type { KuduCashClient } from '@/api/client'
import { KuduCashError } from '@/api/errors'
import { msg } from '@/i18n/msg'
import type { Platform } from '@/platform/platform'
import type { useShellStore } from '@/stores/shell'
import { defineCommand, useCommandRegistry, type Command } from './registry'
import type { UndoRedo } from './undo'
import { confirmDiscardThen } from '@/shell/session'
import { broadcast } from '@/shell/tabs'
import { openBookAt } from '@/features/book/open'
import { useDraftsStore } from '@/stores/drafts'
import { useRecentBooks } from '@/stores/recent'
import { useConnectionStore } from '@/stores/connection'
import { useRegisterSession } from '@/stores/register-session'
import { useSearchSession } from '@/features/search/session'
import { reportCommands } from '@/features/reports/commands'
import { lastReportRoute } from '@/features/reports/state'

export interface GlobalDeps {
  router: Router
  shell: ReturnType<typeof useShellStore>
  client: KuduCashClient
  platform: Platform
  undo: UndoRedo
  /** Reports a failed action (useFailureReport). */
  report: (error: unknown) => void
  /** Moves focus to the next or previous region (F6). */
  cycleRegion: (backwards: boolean) => void
}

/** The global commands of UX-APP-SHELL 7.2 that M5 owns (plan decision 14). */
export function globalCommands(d: GlobalDeps): Command[] {
  const open = () => d.shell.state.kind === 'open'
  const always = () => true
  const go = (path: string) => () => void d.router.push(path)
  const desktop = d.platform.mode === 'desktop'
  const session = useRegisterSession()
  const connection = useConnectionStore()
  const search = useSearchSession()
  const bookId = () => (d.shell.state.kind === 'open' ? d.shell.state.book.book_id : null)
  return [
    defineCommand({
      // FEAT-SEARCH 1.1: opens this session's search with its text selected.
      id: 'search.open',
      label: 'command.search.open',
      shortcut: '/',
      context: 'open',
      group: 'global',
      available: open,
      run: () => {
        search.requestFocus()
        if (d.router.currentRoute.value.path !== '/search')
          void d.router.push({ path: '/search', query: search.lastQuery })
      },
    }),
    defineCommand({
      // In a register it focuses the entry row; elsewhere it opens the last register shown
      // (FEAT-REGISTER 5.1; M7b plan decision 12).
      id: 'transaction.new',
      get label() {
        return session.lastRegister === null && session.overviewFallback?.kind === 'add_account'
          ? msg('command.account.add_an_account')
          : msg('command.transaction.new')
      },
      shortcut: 'N',
      context: 'open',
      group: 'global',
      available: () =>
        open() &&
        (session.lastRegister !== null || session.overviewFallback !== null) &&
        !connection.readOnly,
      unavailableReason: () => {
        if (!open()) return null
        if (session.lastRegister === null && session.overviewFallback === null)
          return 'register.entry.no_register'
        return connection.readOnly ? 'register.entry.paused' : null
      },
      run: () => {
        const last = session.lastRegister
        const fallback = session.overviewFallback
        if (last === null && fallback?.kind === 'add_account') {
          void useCommandRegistry().byId('account.new')?.run()
          return
        }
        const target = last ?? (fallback?.kind === 'register' ? fallback.account : null)
        if (target === null) return
        session.requestNew()
        if (d.router.currentRoute.value.params.accountId !== target)
          void d.router.push(`/accounts/${target}`)
      },
    }),
    defineCommand({
      id: 'palette.open',
      label: 'command.palette.open',
      shortcut: 'Mod+K',
      context: 'open',
      group: 'global',
      available: open,
      run: () => {
        d.shell.paletteQuery = ''
        d.shell.paletteOpen = true
      },
    }),
    defineCommand({
      id: 'history.undo',
      // The label carries the preview when there is one (UX-APP-SHELL 5.4).
      get label() {
        return d.undo.canUndo.value
          ? msg('command.history.undo_summary')
          : msg('command.history.undo')
      },
      labelParams: () => ({ summary: d.undo.undoSummary.value }),
      shortcut: 'Mod+Z',
      context: 'open',
      group: 'global',
      available: () => open() && d.undo.canUndo.value,
      run: () => d.undo.undo(),
    }),
    defineCommand({
      id: 'history.redo',
      get label() {
        return d.undo.canRedo.value
          ? msg('command.history.redo_summary')
          : msg('command.history.redo')
      },
      labelParams: () => ({ summary: d.undo.redoSummary.value }),
      shortcut: 'Mod+Shift+Z',
      extraShortcuts: [{ other: 'Ctrl+Y' }],
      context: 'open',
      group: 'global',
      available: () => open() && d.undo.canRedo.value,
      run: () => d.undo.redo(),
    }),
    defineCommand({
      id: 'go.account',
      label: 'command.go.account',
      shortcut: 'G A',
      context: 'open',
      group: 'global',
      available: open,
      run: () => {
        d.shell.paletteQuery = '@'
        d.shell.paletteOpen = true
      },
    }),
    defineCommand({
      id: 'go.overview',
      label: 'command.go.overview',
      shortcut: 'G O',
      context: 'open',
      group: 'global',
      available: open,
      run: go('/overview'),
    }),
    defineCommand({
      // FEAT-REPORTS-BASIC 1.1: the report viewed last in this book, or Net worth.
      id: 'go.reports',
      label: 'command.go.reports',
      shortcut: 'G R',
      context: 'open',
      group: 'global',
      available: open,
      run: () => {
        const book = bookId()
        if (book !== null) void d.router.push(lastReportRoute(book))
      },
    }),
    ...reportCommands({ router: d.router, bookId }),
    // Import arrives with its spec.
    defineCommand({
      id: 'go.import',
      label: 'command.go.import',
      shortcut: 'G I',
      context: 'open',
      group: 'global',
      available: () => false,
      run: () => undefined,
    }),
    defineCommand({
      id: 'sidebar.toggle',
      label: 'command.sidebar.toggle',
      shortcut: 'Mod+\\',
      context: 'open',
      group: 'global',
      available: open,
      run: () => {
        d.shell.toggleSidebar()
      },
    }),
    defineCommand({
      id: 'region.next',
      label: 'command.region.next',
      shortcut: 'F6',
      context: 'open',
      group: 'global',
      available: open,
      run: () => {
        d.cycleRegion(false)
      },
    }),
    defineCommand({
      id: 'region.previous',
      label: 'command.region.previous',
      shortcut: 'Shift+F6',
      context: 'open',
      group: 'global',
      available: open,
      run: () => {
        d.cycleRegion(true)
      },
    }),
    // F8 itself is the Reka toast viewport's hotkey; this entry is for the help and palette.
    defineCommand({
      id: 'toast.focus',
      label: 'command.toast.focus',
      context: 'open',
      group: 'global',
      available: () => open() && document.querySelector('[data-region="toasts"]') !== null,
      run: () => {
        document.querySelector<HTMLElement>('[data-region="toasts"]')?.focus()
      },
    }),
    defineCommand({
      id: 'help.shortcuts',
      label: 'command.help.open',
      shortcut: '?',
      extraShortcuts: ['Mod+/'],
      context: 'global',
      group: 'global',
      available: always,
      run: () => {
        d.shell.helpOpen = true
      },
    }),
    defineCommand({
      id: 'settings.open',
      label: 'command.settings.open',
      shortcut: 'Mod+,',
      context: 'open',
      group: 'book',
      available: open,
      run: go('/settings'),
    }),
    defineCommand({
      id: 'book.lock',
      label: 'command.book.lock',
      shortcut: 'Mod+Shift+L',
      context: 'open',
      group: 'book',
      available: () => d.shell.state.kind === 'open' && d.shell.state.book.encrypted,
      // Unfinished drafts are confirmed first (UX-APP-SHELL 4.7).
      run: () =>
        confirmDiscardThen(async () => {
          const target = d.shell.target
          let remembered = false
          try {
            if (desktop) {
              // A remembered book unlocks again with one click (FEAT-UNLOCK 4.2).
              remembered = await d.client.call('device_status', {}, { background: true }).then(
                (s) => s.remembered,
                () => false,
              )
              await d.client.call('lock_book', {})
            } else {
              await d.client.call('lock', {})
            }
          } catch (e) {
            d.report(e)
            return
          }
          useDraftsStore().discardAll()
          if (desktop) {
            d.shell.unlockFor(target, { remembered })
          } else {
            broadcast({ type: 'locked', reason: 'session.locked' })
            d.shell.sessionLost(new KuduCashError('session.locked'))
          }
        }),
    }),
    defineCommand({
      id: 'book.lockEverywhere',
      label: 'command.book.lock_everywhere',
      context: 'open',
      group: 'book',
      available: () => open() && !desktop,
      run: () =>
        confirmDiscardThen(async () => {
          try {
            await d.client.call('lock_everywhere', {})
          } catch (e) {
            d.report(e)
            return
          }
          useDraftsStore().discardAll()
          // Other tabs show "Locked on another device or tab." (FEAT-UNLOCK 5.2).
          broadcast({ type: 'locked', reason: 'session.locked_elsewhere' })
          d.shell.sessionLost(new KuduCashError('session.locked'))
        }),
    }),
    defineCommand({
      id: 'book.close',
      label: 'command.book.close',
      context: 'open',
      group: 'book',
      available: () => open() && desktop,
      // The window stays and shows the start screen (FEAT-BOOK-CREATE-AC20).
      run: () =>
        confirmDiscardThen(async () => {
          try {
            await d.client.call('close_book', {})
          } catch (e) {
            d.report(e)
            return
          }
          useDraftsStore().discardAll()
          d.shell.toStart()
        }),
    }),
    defineCommand({
      id: 'window.close',
      label: 'command.window.close',
      shortcut: { other: 'Mod+W', desktopOnly: true },
      context: 'global',
      group: 'global',
      available: () => desktop,
      run: () =>
        confirmDiscardThen(() => {
          d.platform.closeWindow()
          return Promise.resolve()
        }),
    }),
    defineCommand({
      id: 'book.open',
      label: 'command.book.open',
      shortcut: { other: 'Mod+O', desktopOnly: true },
      context: 'global',
      group: 'book',
      available: () => desktop,
      run: async () => {
        try {
          const path = await d.platform.chooseBookFile()
          if (path === null) return
          const problem = await openBookAt(path, {
            client: d.client,
            router: d.router,
            shell: d.shell,
            recent: useRecentBooks(),
          })
          // Only a window without a book opens here, so the start screen shows the problem.
          if (problem) {
            d.shell.toStart()
            d.shell.openProblem = { path, problem }
          }
        } catch (e) {
          d.report(e)
        }
      },
    }),
    defineCommand({
      id: 'book.create',
      label: 'command.book.create',
      context: 'global',
      group: 'book',
      available: () => d.shell.state.kind === 'start',
      run: go('/start/create'),
    }),
    defineCommand({
      id: 'nav.back',
      label: 'command.nav.back',
      shortcut: { mac: 'Mod+[', other: 'Alt+ArrowLeft', desktopOnly: true },
      context: 'global',
      group: 'global',
      available: () => desktop,
      run: () => {
        d.router.back()
      },
    }),
    defineCommand({
      id: 'nav.forward',
      label: 'command.nav.forward',
      shortcut: { mac: 'Mod+]', other: 'Alt+ArrowRight', desktopOnly: true },
      context: 'global',
      group: 'global',
      available: () => desktop,
      run: () => {
        d.router.forward()
      },
    }),
    defineCommand({
      id: 'zoom.in',
      label: 'command.zoom.in',
      shortcut: { other: 'Mod+=', desktopOnly: true },
      context: 'global',
      group: 'global',
      available: () => desktop,
      run: () => {
        d.platform.zoom('in')
      },
    }),
    defineCommand({
      id: 'zoom.out',
      label: 'command.zoom.out',
      shortcut: { other: 'Mod+-', desktopOnly: true },
      context: 'global',
      group: 'global',
      available: () => desktop,
      run: () => {
        d.platform.zoom('out')
      },
    }),
    defineCommand({
      id: 'zoom.reset',
      label: 'command.zoom.reset',
      shortcut: { other: 'Mod+0', desktopOnly: true },
      context: 'global',
      group: 'global',
      available: () => desktop,
      run: () => {
        d.platform.zoom('reset')
      },
    }),
  ]
}

import type { Router } from 'vue-router'
import type { OcashClient } from '@/api/client'
import { OcashError } from '@/api/errors'
import { msg } from '@/i18n/msg'
import type { Platform } from '@/platform/platform'
import type { useShellStore } from '@/stores/shell'
import { defineCommand, type Command } from './registry'
import type { UndoRedo } from './undo'
import { confirmDiscardThen } from '@/shell/session'
import { useDraftsStore } from '@/stores/drafts'

export interface GlobalDeps {
  router: Router
  shell: ReturnType<typeof useShellStore>
  client: OcashClient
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
  return [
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
    // Reports and Import arrive with their specs.
    defineCommand({
      id: 'go.reports',
      label: 'command.go.reports',
      shortcut: 'G R',
      context: 'open',
      group: 'global',
      available: () => false,
      run: () => undefined,
    }),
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
          try {
            await d.client.call(desktop ? 'lock_book' : 'lock', {})
          } catch (e) {
            d.report(e)
            return
          }
          useDraftsStore().discardAll()
          d.shell.sessionLost(new OcashError(desktop ? 'session.missing' : 'session.locked'))
        }),
    }),
    defineCommand({
      id: 'book.close',
      label: 'command.book.close',
      shortcut: { other: 'Mod+W', desktopOnly: true },
      context: 'open',
      group: 'book',
      available: () => open() && desktop,
      run: async () => {
        await d.client.call('close_book', {})
        d.shell.sessionLost(new OcashError('session.missing'))
      },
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

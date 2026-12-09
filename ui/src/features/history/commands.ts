import type { Router } from 'vue-router'
import { defineCommand, type Command } from '@/commands/registry'
import { useConnectionStore } from '@/stores/connection'
import type { useShellStore } from '@/stores/shell'
import { useShortenHistory } from './shorten'

/** The book-wide history commands of FEAT-HISTORY's UX notes. */
export function historyCommands(d: {
  router: Router
  shell: ReturnType<typeof useShellStore>
}): Command[] {
  const open = () => d.shell.state.kind === 'open'
  const connection = useConnectionStore()
  const shorten = useShortenHistory()
  return [
    defineCommand({
      id: 'history.open',
      label: 'command.history.open',
      shortcut: 'G H',
      context: 'open',
      group: 'book',
      available: open,
      run: () => void d.router.push('/history'),
    }),
    defineCommand({
      id: 'history.compact',
      label: 'command.history.compact',
      context: 'open',
      group: 'book',
      // Not while the connection is lost (UX-APP-SHELL 11.2), nor while it runs.
      available: () => open() && !connection.readOnly && !shorten.compacting,
      run: async () => {
        if (d.router.currentRoute.value.path !== '/history') await d.router.push('/history')
        shorten.open()
      },
    }),
  ]
}

/** Commands of the book-wide history view. */
export function historyViewCommands(o: {
  filterActive: () => boolean
  clearFilters: () => void
}): Command[] {
  return [
    defineCommand({
      id: 'history.clearFilters',
      label: 'command.history.clear_filters',
      context: 'view:history',
      group: 'view',
      available: o.filterActive,
      run: o.clearFilters,
    }),
  ]
}

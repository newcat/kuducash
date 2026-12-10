import type { Router } from 'vue-router'
import { defineCommand, type Command } from '@/commands/registry'
import { useConnectionStore } from '@/stores/connection'
import type { useShellStore } from '@/stores/shell'
import { usePriceDialog } from './dialog'

/** The book-wide prices commands of FEAT-PRICES' UX notes. */
export function pricesCommands(d: {
  router: Router
  shell: ReturnType<typeof useShellStore>
}): Command[] {
  const open = () => d.shell.state.kind === 'open'
  const connection = useConnectionStore()
  const dialog = usePriceDialog()
  return [
    defineCommand({
      id: 'prices.open',
      label: 'command.prices.open',
      shortcut: 'G P',
      context: 'open',
      group: 'book',
      available: open,
      run: () => void d.router.push('/prices'),
    }),
    defineCommand({
      // On a price list it preselects that commodity (FEAT-PRICES UX notes).
      id: 'prices.add',
      label: 'command.prices.add',
      context: 'open',
      group: 'book',
      available: () => open() && !connection.readOnly,
      run: () => {
        const route = d.router.currentRoute.value
        const id = route.meta.view === 'price-list' ? route.params.commodityId : undefined
        dialog.openAdd(typeof id === 'string' ? { commodity: id } : {})
      },
    }),
  ]
}

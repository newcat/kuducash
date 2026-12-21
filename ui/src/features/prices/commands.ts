import type { Router } from 'vue-router'
import type { PriceListRowDto } from '@/api/generated/types'
import { defineCommand, type Command } from '@/commands/registry'
import { useConnectionStore } from '@/stores/connection'
import type { useShellStore } from '@/stores/shell'
import { usePriceDialog } from './dialog'
import { rowActions, type RowAction } from './present'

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
      // Opens Update prices on today's date and starts fetching (FEAT-PRICE-PROVIDERS 5.3).
      id: 'prices.fetch',
      label: 'command.prices.fetch',
      context: 'open',
      group: 'book',
      available: () => open() && !connection.readOnly,
      run: () => void d.router.push({ path: '/prices', query: { fetch: '1' } }),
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

/** Commands of Update prices. */
export function pricesViewCommands(o: {
  showAll: () => boolean
  toggle: () => void
  /** The row of the field that had the focus last: what its actions apply to. */
  openProvider: () => { available: boolean; run: () => void }
  editOnlinePrice: () => { available: boolean; run: () => void }
}): Command[] {
  return [
    defineCommand({
      id: 'prices.openProvider',
      label: 'command.prices.open_provider',
      context: 'view:prices',
      group: 'view',
      available: () => o.openProvider().available,
      run: () => {
        o.openProvider().run()
      },
    }),
    defineCommand({
      id: 'commodity.editOnlinePrice',
      label: 'command.commodity.edit_online_price',
      context: 'view:prices',
      group: 'view',
      available: () => o.editOnlinePrice().available,
      run: () => {
        o.editOnlinePrice().run()
      },
    }),
    defineCommand({
      id: 'prices.showAll',
      // One command whose label follows its state (FEAT-PRICES UX notes).
      get label() {
        return o.showAll() ? 'command.prices.show_held' : 'command.prices.show_all'
      },
      context: 'view:prices',
      group: 'view',
      available: () => true,
      run: o.toggle,
    }),
  ]
}

/** Commands of one commodity's price list: each applies to the selected price's actions. */
export function priceListCommands(o: {
  selected: () => PriceListRowDto | null
  run: (action: RowAction, row: PriceListRowDto) => void
  readOnly: () => boolean
}): Command[] {
  const view = 'view:price-list'
  const can = (action: RowAction): boolean => {
    const row = o.selected()
    if (row === null || !rowActions(row).includes(action)) return false
    return action === 'edit' || action === 'delete' ? !o.readOnly() : true
  }
  const make = (
    id: string,
    label: Command['label'],
    action: RowAction,
    shortcut?: Command['shortcut'],
  ): Command =>
    defineCommand({
      id,
      label,
      ...(shortcut === undefined ? {} : { shortcut }),
      context: view,
      group: 'view',
      available: () => can(action),
      run: () => {
        const row = o.selected()
        if (row) o.run(action, row)
      },
    })
  return [
    make('price.edit', 'command.price.edit', 'edit', 'Enter'),
    make('price.delete', 'command.price.delete', 'delete', {
      other: 'Delete',
      mac: 'Mod+Backspace',
    }),
    make('price.goToTransaction', 'command.price.go_to_transaction', 'goToTransaction', 'J'),
    make('price.history', 'command.price.history', 'history'),
  ]
}

/** Commands of a commodity's price list that are about the commodity, not a price. */
export function commodityPriceCommands(o: {
  edit: () => void
  /** Whether the Online price section is on screen. */
  shown: () => boolean
  readOnly: () => boolean
}): Command[] {
  return [
    defineCommand({
      id: 'commodity.editOnlinePrice',
      label: 'command.commodity.edit_online_price',
      context: 'view:price-list',
      group: 'view',
      available: () => o.shown() && !o.readOnly(),
      run: o.edit,
    }),
  ]
}

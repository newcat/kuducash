import { defineCommand, type Command } from '@/commands/registry'

/** What the register's view commands act on; RegisterView supplies them. */
export interface RegisterViewOps {
  /** The account has sub-accounts and isn't a group (a group always includes them). */
  canToggleSubaccounts(): boolean
  toggleSubaccounts(): void
  oldestFirst(): boolean
  reverseOrder(): void
  goToDate(): void
  filterActive(): boolean
  clearFilters(): void
}

/** The register's view commands (FEAT-REGISTER, UX notes: Commands). */
export function registerViewCommands(ops: RegisterViewOps): Command[] {
  return [
    defineCommand({
      id: 'register.includeSubaccounts',
      label: 'command.register.include_subaccounts',
      context: 'view:register',
      available: () => ops.canToggleSubaccounts(),
      run: () => {
        ops.toggleSubaccounts()
      },
    }),
    defineCommand({
      id: 'register.reverseOrder',
      get label() {
        return ops.oldestFirst() ? 'command.register.newest_first' : 'command.register.oldest_first'
      },
      context: 'view:register',
      available: () => true,
      run: () => {
        ops.reverseOrder()
      },
    }),
    defineCommand({
      id: 'register.goToDate',
      label: 'command.register.go_to_date',
      context: 'view:register',
      available: () => true,
      run: () => {
        ops.goToDate()
      },
    }),
    defineCommand({
      id: 'register.clearFilters',
      label: 'command.register.clear_filters',
      context: 'view:register',
      available: () => ops.filterActive(),
      run: () => {
        ops.clearFilters()
      },
    }),
  ]
}

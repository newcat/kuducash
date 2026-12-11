import { defineCommand, type Command } from '@/commands/registry'
import type { AccountDto, RegisterEntryDto, RowStatusDto } from '@/api/generated/types'
import type { MessageKey } from '@/i18n/msg'
import { rowAccount } from './present'

/** What the register's commands do; RegisterView wires these to actions, dialogs and routes. */
export interface RegisterOps {
  /** The account has sub-accounts and isn't a group (a group always includes them). */
  canToggleSubaccounts: () => boolean
  toggleSubaccounts: () => void
  oldestFirst: () => boolean
  reverseOrder: () => void
  goToDate: () => void
  /** Opens search with the filter's text and period, in all accounts (FEAT-SEARCH 1.3). */
  searchAll: () => void
  filterActive: () => boolean
  clearFilters: () => void
  focusFilter: () => void
  remove: (entry: RegisterEntryDto) => void
  openVoid: (entry: RegisterEntryDto) => void
  unvoid: (entry: RegisterEntryDto) => void
  setCleared: (account: string, entry: RegisterEntryDto, cleared: boolean) => void
  /** One other account opens its register; several open a menu of them. */
  goToOther: (entry: RegisterEntryDto, others: string[]) => void
  /** The row's status as shown, including a change that is on its way to the core. */
  status: (entry: RegisterEntryDto) => RowStatusDto
  /** An entry or edit row has changes, and focus is in it or in the palette. */
  editing: () => boolean
  saveEntry: () => void
  discardEntry: () => void
  /** The connection is read-only (M7b plan decision 13). */
  readOnly: () => boolean
  expert: () => boolean
  /** The entry row is active with its simple row (no split editor open yet). */
  canSplit: () => boolean
  split: () => void
  /** A split line had focus last. */
  canRemoveSplitLine: () => boolean
  removeSplitLine: () => void
  /**
   * Enter may edit the selected row from here: not from a button or link, whose Enter is its
   * own, and not from inside the entry or edit row.
   */
  canEditFromFocus: () => boolean
  edit: (entry: RegisterEntryDto) => void
  duplicate: (entry: RegisterEntryDto) => void
  /** The row's lines are shown (FEAT-REGISTER 2.7). */
  linesShown: (entry: RegisterEntryDto) => boolean
  toggleLines: (entry: RegisterEntryDto) => void
  /** Expert mode's Show all splits (§2.7). */
  showAllSplits: () => boolean
  toggleShowAllSplits: () => void
  /** Opens the transaction's history (FEAT-HISTORY 1.2). */
  showHistory: (entry: RegisterEntryDto) => void
}

export interface RegisterContext {
  selected: () => RegisterEntryDto | null
  account: () => AccountDto
  /** The register's accounts: the account and, with Include sub-accounts, its descendants. */
  scope: () => ReadonlySet<string>
  ops: RegisterOps
}

const isCategory = (a: AccountDto) => a.class === 'income' || a.class === 'expense'

/** The other accounts of a row: its splits outside the scope, in split order. */
export function otherAccounts(entry: RegisterEntryDto, scope: ReadonlySet<string>): string[] {
  return [...new Set(entry.transaction.splits.map((s) => s.account).filter((id) => !scope.has(id)))]
}

/** The register's commands (FEAT-REGISTER, UX notes: Commands), all in the register's view. */
export function registerCommands(ctx: RegisterContext): Command[] {
  const { ops } = ctx
  const view = 'view:register' as const
  const selected = ctx.selected
  const voided = (e: RegisterEntryDto) => e.transaction.void !== null

  /** Why Mark as cleared can't run on the selected row, or null when it can. */
  const clearedBlock = (): MessageKey | 'none' | null => {
    const e = selected()
    if (e === null || isCategory(ctx.account())) return 'none'
    if (voided(e)) return 'register.explain.voided'
    if (rowAccount(e, ctx.scope()) === null) return 'register.explain.several_accounts'
    if (ops.status(e) === 'reconciled') return 'register.explain.reconciled'
    return null
  }

  const paused = (): MessageKey | null => (ops.readOnly() ? 'register.entry.paused' : null)

  return [
    defineCommand({
      id: 'transaction.save',
      label: 'command.transaction.save',
      shortcut: 'Enter',
      context: view,
      available: () => ops.editing() && !ops.readOnly(),
      unavailableReason: () => (ops.editing() ? paused() : null),
      run: () => {
        ops.saveEntry()
      },
    }),
    defineCommand({
      id: 'transaction.discardChanges',
      label: 'command.transaction.discard_changes',
      shortcut: 'Escape',
      context: view,
      available: () => ops.editing(),
      run: () => {
        ops.discardEntry()
      },
    }),
    defineCommand({
      id: 'transaction.edit',
      label: 'command.transaction.edit',
      shortcut: 'Enter',
      context: view,
      available: () => {
        const e = selected()
        return e !== null && !voided(e) && !ops.readOnly() && ops.canEditFromFocus()
      },
      unavailableReason: () => {
        const e = selected()
        if (e === null || !ops.canEditFromFocus()) return null
        return voided(e) ? 'register.explain.voided' : paused()
      },
      run: () => {
        const e = selected()
        if (e) ops.edit(e)
      },
    }),
    defineCommand({
      id: 'transaction.duplicate',
      label: 'command.transaction.duplicate',
      context: view,
      available: () => selected() !== null && !ops.readOnly(),
      unavailableReason: () => (selected() !== null ? paused() : null),
      run: () => {
        const e = selected()
        if (e) ops.duplicate(e)
      },
    }),
    defineCommand({
      id: 'transaction.split',
      get label(): MessageKey {
        return ops.expert()
          ? 'command.transaction.split_expert.expert'
          : 'command.transaction.split'
      },
      context: view,
      available: () => ops.canSplit() && !ops.readOnly(),
      unavailableReason: () => (ops.canSplit() ? paused() : null),
      run: () => {
        ops.split()
      },
    }),
    defineCommand({
      id: 'transaction.removeSplitLine',
      label: 'command.transaction.remove_split_line',
      context: view,
      available: () => ops.canRemoveSplitLine(),
      run: () => {
        ops.removeSplitLine()
      },
    }),
    defineCommand({
      id: 'transaction.toggleLines',
      get label(): MessageKey {
        const e = selected()
        const shown = e !== null && ops.linesShown(e)
        if (ops.expert())
          return shown
            ? 'command.transaction.hide_lines_expert.expert'
            : 'command.transaction.show_lines_expert.expert'
        return shown ? 'command.transaction.hide_lines' : 'command.transaction.show_lines'
      },
      shortcut: 'Space',
      context: view,
      // Space on a button is the button's own; in a row that can't expand, it does nothing.
      available: () => {
        const e = selected()
        return e !== null && !voided(e) && e.lines.length > 0 && ops.canEditFromFocus()
      },
      run: () => {
        const e = selected()
        if (e) ops.toggleLines(e)
      },
    }),
    defineCommand({
      id: 'register.showAllSplits',
      label: 'command.register.show_all_splits.expert',
      context: view,
      available: () => ops.expert(),
      run: () => {
        ops.toggleShowAllSplits()
      },
    }),
    defineCommand({
      id: 'transaction.delete',
      label: 'command.transaction.delete',
      shortcut: { other: 'Delete', mac: 'Mod+Backspace' },
      context: view,
      available: () => selected() !== null,
      run: () => {
        const e = selected()
        if (e) ops.remove(e)
      },
    }),
    defineCommand({
      id: 'transaction.void',
      label: 'command.transaction.void',
      context: view,
      available: () => {
        const e = selected()
        return e !== null && !voided(e)
      },
      unavailableReason: () => {
        const e = selected()
        return e !== null && voided(e) ? 'register.explain.voided' : null
      },
      run: () => {
        const e = selected()
        if (e) ops.openVoid(e)
      },
    }),
    defineCommand({
      id: 'transaction.unvoid',
      label: 'command.transaction.unvoid',
      context: view,
      available: () => {
        const e = selected()
        return e !== null && voided(e)
      },
      run: () => {
        const e = selected()
        if (e) ops.unvoid(e)
      },
    }),
    defineCommand({
      id: 'transaction.toggleCleared',
      get label(): MessageKey {
        const e = selected()
        return e !== null && ops.status(e) === 'cleared'
          ? 'command.transaction.mark_not_cleared'
          : 'command.transaction.mark_cleared'
      },
      shortcut: 'C',
      context: view,
      available: () => clearedBlock() === null,
      unavailableReason: () => {
        const block = clearedBlock()
        return block === 'none' ? null : block
      },
      run: () => {
        const e = selected()
        const account = e === null ? null : rowAccount(e, ctx.scope())
        if (e && account !== null) ops.setCleared(account, e, ops.status(e) !== 'cleared')
      },
    }),
    defineCommand({
      id: 'transaction.goToOther',
      label: 'command.transaction.go_to_other',
      shortcut: 'J',
      context: view,
      available: () => {
        const e = selected()
        return e !== null && otherAccounts(e, ctx.scope()).length > 0
      },
      run: () => {
        const e = selected()
        if (e) ops.goToOther(e, otherAccounts(e, ctx.scope()))
      },
    }),
    defineCommand({
      id: 'transaction.history',
      label: 'command.transaction.history',
      context: view,
      available: () => selected() !== null,
      run: () => {
        const e = selected()
        if (e) ops.showHistory(e)
      },
    }),
    defineCommand({
      id: 'register.filter',
      label: 'command.register.filter',
      shortcut: 'F',
      context: view,
      available: () => true,
      run: () => {
        ops.focusFilter()
      },
    }),
    defineCommand({
      id: 'register.clearFilters',
      label: 'command.register.clear_filters',
      context: view,
      available: () => ops.filterActive(),
      run: () => {
        ops.clearFilters()
      },
    }),
    defineCommand({
      id: 'register.includeSubaccounts',
      label: 'command.register.include_subaccounts',
      context: view,
      available: () => ops.canToggleSubaccounts(),
      run: () => {
        ops.toggleSubaccounts()
      },
    }),
    defineCommand({
      id: 'register.goToDate',
      label: 'command.register.go_to_date',
      context: view,
      available: () => true,
      run: () => {
        ops.goToDate()
      },
    }),
    defineCommand({
      id: 'register.searchAll',
      label: 'command.register.search_all',
      context: view,
      available: () => true,
      run: () => {
        ops.searchAll()
      },
    }),
    defineCommand({
      id: 'register.reverseOrder',
      get label(): MessageKey {
        return ops.oldestFirst() ? 'command.register.newest_first' : 'command.register.oldest_first'
      },
      context: view,
      available: () => true,
      run: () => {
        ops.reverseOrder()
      },
    }),
  ]
}

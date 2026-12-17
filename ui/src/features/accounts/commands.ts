import { defineCommand, type Command } from '@/commands/registry'
import type { AccountDto } from '@/api/generated/types'
import type { MenuItem } from '@/design-system/components/menu'
import { msg, type MessageKey } from '@/i18n/msg'

/** What the account commands do; the shell wires these to dialogs, actions and routes. */
export interface AccountOps {
  open(id: string): void
  add(opts: { category?: boolean; parent?: string }): void
  edit(id: string): void
  rename(id: string): void
  move(id: string): void
  merge(id: string): void
  setHidden(id: string, hidden: boolean): void
  remove(id: string): void
  toggleShowHidden(): void
  startingBalances(): void
  /** Opens the account's history (FEAT-HISTORY 1.3). */
  history(id: string): void
  /** Opens the statement dialog (FEAT-RECONCILE 3), pre-filled from a pending statement. */
  reconcile(id: string): void
  /** Whether Reconcile… is offered for the account (FEAT-RECONCILE 1.1). */
  reconcilable(a: AccountDto): boolean
  /** Opens the statement import for the account, or asks for one when null (FEAT-IMPORT-BANK 1). */
  importStatement(id: string | null): void
  /** Whether a statement can be imported into the account (FEAT-IMPORT-BANK 1.3). */
  statementEligible(a: AccountDto): boolean
  /** Opens Add a price for the account's commodity (FEAT-PRICES 1.2, UX notes). */
  addPrice(a: AccountDto): void
  /** Whether the account's row shows a Missing or Stale price marker (FEAT-PRICES 1.2, UX notes). */
  needsPrice(a: AccountDto): boolean
}

const isCategory = (a: AccountDto) => a.class === 'income' || a.class === 'expense'
const childLabel = (a: AccountDto | null): MessageKey =>
  a && isCategory(a) ? 'command.account.new_sub_category' : 'command.account.new_child'
const historyLabel = (a: AccountDto | null): MessageKey =>
  a && isCategory(a) ? 'command.account.history_category' : 'command.account.history'
/** "Continue reconciling" while a statement is pending (M7d decision 11). */
const reconcileLabel = (a: AccountDto | null): MessageKey =>
  a?.pending_statement ? 'command.account.continue_reconciling' : 'command.account.reconcile'

/**
 * The commands of FEAT-ACCOUNTS 8. `current` is the account they act on: the open account's
 * view, or the focused tree row; the ones that need an account aren't available without one.
 */
export function accountCommands(
  current: () => AccountDto | null,
  ops: AccountOps,
  showHidden: () => boolean,
): Command[] {
  const on =
    (run: (a: AccountDto) => void, when: (a: AccountDto) => boolean = () => true) =>
    () => ({
      available: () => {
        const a = current()
        return a !== null && when(a)
      },
      run: () => {
        const a = current()
        if (a) run(a)
      },
    })
  return [
    defineCommand({
      id: 'account.new',
      label: 'command.account.new',
      context: 'open',
      available: () => true,
      run: () => {
        ops.add({})
      },
    }),
    defineCommand({
      id: 'account.newCategory',
      label: 'command.account.new_category',
      context: 'open',
      available: () => true,
      run: () => {
        ops.add({ category: true })
      },
    }),
    defineCommand({
      id: 'account.newChild',
      get label() {
        return childLabel(current())
      },
      context: 'open',
      ...on((a) => {
        ops.add({ parent: a.id })
      })(),
    }),
    defineCommand({
      id: 'account.edit',
      label: 'command.account.edit',
      context: 'open',
      ...on((a) => {
        ops.edit(a.id)
      })(),
    }),
    defineCommand({
      id: 'account.history',
      get label() {
        return historyLabel(current())
      },
      context: 'open',
      ...on((a) => {
        ops.history(a.id)
      })(),
    }),
    defineCommand({
      id: 'account.reconcile',
      get label() {
        return reconcileLabel(current())
      },
      context: 'open',
      ...on(
        (a) => {
          ops.reconcile(a.id)
        },
        (a) => ops.reconcilable(a),
      )(),
    }),
    // Only where the tree warns about a missing or old price (FEAT-PRICES 1.2, UX notes).
    defineCommand({
      id: 'account.addPrice',
      label: 'command.account.add_price',
      context: 'open',
      ...on(
        (a) => {
          ops.addPrice(a)
        },
        (a) => ops.needsPrice(a),
      )(),
    }),
    // Eligible account or register: that account; the palette without one asks for the
    // account (FEAT-IMPORT-BANK 1.1–1.3).
    defineCommand({
      id: 'account.importStatement',
      label: 'command.account.import_statement',
      context: 'open',
      available: () => {
        const a = current()
        return a === null || ops.statementEligible(a)
      },
      unavailableReason: () => {
        const a = current()
        return a !== null && !ops.statementEligible(a) ? msg('import_bank.not_eligible') : null
      },
      run: () => {
        const a = current()
        if (a === null) ops.importStatement(null)
        else if (ops.statementEligible(a)) ops.importStatement(a.id)
      },
    }),
    // The sidebar's Import main area (FEAT-IMPORT-BANK 1.6, UX-APP-SHELL 3.2.3): never
    // unavailable because of the open view; asks when the account can't take statements.
    defineCommand({
      id: 'import.statement',
      label: 'command.import.statement',
      shortcut: 'G I',
      context: 'open',
      group: 'global',
      available: () => true,
      run: () => {
        const a = current()
        ops.importStatement(a !== null && ops.statementEligible(a) ? a.id : null)
      },
    }),
    defineCommand({
      id: 'account.rename',
      label: 'command.account.rename',
      context: 'open',
      ...on((a) => {
        ops.rename(a.id)
      })(),
    }),
    defineCommand({
      id: 'account.move',
      label: 'command.account.move',
      context: 'open',
      ...on((a) => {
        ops.move(a.id)
      })(),
    }),
    defineCommand({
      id: 'account.merge',
      label: 'command.account.merge',
      context: 'open',
      ...on((a) => {
        ops.merge(a.id)
      })(),
    }),
    defineCommand({
      id: 'account.hide',
      label: 'command.account.hide',
      context: 'open',
      ...on(
        (a) => {
          ops.setHidden(a.id, true)
        },
        (a) => !a.hidden,
      )(),
    }),
    defineCommand({
      id: 'account.unhide',
      label: 'command.account.unhide',
      context: 'open',
      ...on(
        (a) => {
          ops.setHidden(a.id, false)
        },
        (a) => a.hidden,
      )(),
    }),
    defineCommand({
      id: 'account.delete',
      label: 'command.account.delete',
      context: 'open',
      ...on((a) => {
        ops.remove(a.id)
      })(),
    }),
    defineCommand({
      id: 'account.showHidden',
      // The label says what running it does now (UX-APP-SHELL 3.1.4).
      get label(): MessageKey {
        return showHidden() ? 'command.account.hide_hidden' : 'command.account.show_hidden'
      },
      context: 'open',
      available: () => true,
      run: () => {
        ops.toggleShowHidden()
      },
    }),
    defineCommand({
      id: 'settings.startingBalances',
      label: 'command.settings.starting_balances',
      context: 'open',
      available: () => true,
      run: () => {
        ops.startingBalances()
      },
    }),
  ]
}

/** The tree row's context menu, in §8's order. */
export function treeMenuItems(
  a: AccountDto,
  ops: AccountOps,
  t: (key: MessageKey) => string,
): MenuItem[] {
  const item = (id: string, label: MessageKey, run: () => void): MenuItem => ({
    id,
    label: t(label),
    run,
  })
  return [
    item('account.open', 'command.account.open', () => {
      ops.open(a.id)
    }),
    item('account.newChild', childLabel(a), () => {
      ops.add({ parent: a.id })
    }),
    item('account.edit', 'command.account.edit', () => {
      ops.edit(a.id)
    }),
    // After Edit account… (FEAT-HISTORY 1.3, amending FEAT-ACCOUNTS' UX notes).
    item('account.history', historyLabel(a), () => {
      ops.history(a.id)
    }),
    // After Show history (FEAT-RECONCILE 1.2, amending FEAT-ACCOUNTS' UX notes).
    ...(ops.reconcilable(a)
      ? [
          item('account.reconcile', reconcileLabel(a), () => {
            ops.reconcile(a.id)
          }),
        ]
      : []),
    // After Reconcile… (FEAT-IMPORT-BANK 1.1).
    ...(ops.statementEligible(a)
      ? [
          item('account.importStatement', 'command.account.import_statement', () => {
            ops.importStatement(a.id)
          }),
        ]
      : []),
    item('account.rename', 'command.account.rename', () => {
      ops.rename(a.id)
    }),
    item('account.move', 'command.account.move', () => {
      ops.move(a.id)
    }),
    item('account.merge', 'command.account.merge', () => {
      ops.merge(a.id)
    }),
    a.hidden
      ? item('account.unhide', 'command.account.unhide', () => {
          ops.setHidden(a.id, false)
        })
      : item('account.hide', 'command.account.hide', () => {
          ops.setHidden(a.id, true)
        }),
    {
      ...item('account.delete', 'command.account.delete', () => {
        ops.remove(a.id)
      }),
      danger: true,
    },
  ]
}

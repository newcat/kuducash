import type { ReconcileRowDto } from '@/api/generated/types'
import { defineCommand, type Command } from '@/commands/registry'

/** What the reconcile view's commands do (FEAT-RECONCILE 8); the view implements it. */
export interface ReconcileOps {
  toggle: (row: ReconcileRowDto) => void | Promise<void>
  tickAll: () => void | Promise<void>
  untickAll: () => void | Promise<void>
  editStatement: () => void
  adjust: () => void
  finish: () => void | Promise<void>
  later: () => void | Promise<void>
  stop: () => void
  balanced: () => boolean
  /** No tick on its way and the summary current (Finish and the adjustment wait for it). */
  settled: () => boolean
  /** The row the grid's focus is on, when focus is on a row and not in a field or button. */
  focusedRow: () => ReconcileRowDto | null
  /** Whether the row is ticked, with ticks on their way to the core included. */
  ticked: (row: ReconcileRowDto) => boolean
}

/** The reconcile view's commands (FEAT-RECONCILE 8), in the `view:reconcile` context. */
export function reconcileCommands(ops: ReconcileOps): Command[] {
  const view = 'view:reconcile' as const
  return [
    defineCommand({
      id: 'reconcile.toggle',
      get label() {
        const r = ops.focusedRow()
        return r !== null && ops.ticked(r) ? 'command.reconcile.untick' : 'command.reconcile.tick'
      },
      shortcut: 'Space',
      context: view,
      // Space in a field types a space; on a button it's the button's own (§8).
      available: () => ops.focusedRow() !== null,
      run: () => {
        const r = ops.focusedRow()
        if (r) return ops.toggle(r)
      },
    }),
    defineCommand({
      id: 'reconcile.tickAll',
      label: 'command.reconcile.tick_all',
      context: view,
      available: () => true,
      run: () => ops.tickAll(),
    }),
    defineCommand({
      id: 'reconcile.untickAll',
      label: 'command.reconcile.untick_all',
      context: view,
      available: () => true,
      run: () => ops.untickAll(),
    }),
    defineCommand({
      id: 'reconcile.editStatement',
      label: 'command.reconcile.edit_statement',
      context: view,
      available: () => true,
      run: () => {
        ops.editStatement()
      },
    }),
    defineCommand({
      id: 'reconcile.adjust',
      label: 'command.reconcile.adjust',
      context: view,
      available: () => !ops.balanced() && ops.settled(),
      run: () => {
        ops.adjust()
      },
    }),
    defineCommand({
      id: 'reconcile.finish',
      label: 'command.reconcile.finish',
      shortcut: 'Mod+Enter',
      context: view,
      available: () => ops.balanced() && ops.settled(),
      run: () => ops.finish(),
    }),
    defineCommand({
      id: 'reconcile.later',
      label: 'command.reconcile.later',
      context: view,
      available: () => true,
      run: () => ops.later(),
    }),
    defineCommand({
      id: 'reconcile.stop',
      label: 'command.reconcile.stop',
      context: view,
      available: () => true,
      run: () => {
        ops.stop()
      },
    }),
  ]
}

import { defineCommand, type Command } from '@/commands/registry'

/** What the review's commands do (FEAT-IMPORT-BANK 11); the review implements it. */
export interface ReviewOps {
  /** Set category… applies to the selected New lines. */
  canSetCategory: () => boolean
  setCategory: () => void
  /** Skip applies to the selected lines that aren't skipped, imported or problems. */
  canSkip: () => boolean
  skip: () => void | Promise<void>
  /** Include restores the selected skipped lines. */
  canInclude: () => boolean
  include: () => void | Promise<void>
  /** At least one line is ready and nothing else is running. */
  canCommit: () => boolean
  commit: () => void | Promise<void>
}

/** The review's commands (FEAT-IMPORT-BANK 11), in the `view:import` context. */
export function reviewCommands(ops: ReviewOps): Command[] {
  const view = 'view:import' as const
  return [
    defineCommand({
      id: 'import.setCategory',
      label: 'command.import.set_category',
      shortcut: 'K',
      context: view,
      available: () => ops.canSetCategory(),
      run: () => {
        ops.setCategory()
      },
    }),
    defineCommand({
      id: 'import.skip',
      label: 'command.import.skip',
      shortcut: 'Delete',
      context: view,
      available: () => ops.canSkip(),
      run: () => ops.skip(),
    }),
    defineCommand({
      id: 'import.include',
      label: 'command.import.include',
      shortcut: 'Shift+Delete',
      context: view,
      available: () => ops.canInclude(),
      run: () => ops.include(),
    }),
    defineCommand({
      id: 'import.commit',
      label: 'command.import.commit',
      shortcut: 'Mod+Enter',
      context: view,
      available: () => ops.canCommit(),
      run: () => ops.commit(),
    }),
  ]
}

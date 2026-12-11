import type { MatchChoiceDto as MatchChoice } from '@/api/generated/types'
import { defineCommand, type Command } from '@/commands/registry'

/** What the review's commands do (FEAT-IMPORT-BANK 11); the review implements it. */
export interface ReviewOps {
  /** Set category… applies to the selected New lines. */
  canSetCategory: () => boolean
  setCategory: () => void
  /** Accept suggestion applies to the selected New lines whose category is a suggestion. */
  canAcceptSuggestion: () => boolean
  acceptSuggestion: () => void | Promise<void>
  /** Skip applies to the selected lines that aren't skipped, imported or problems. */
  canSkip: () => boolean
  skip: () => void | Promise<void>
  /** Include restores the selected skipped lines. */
  canInclude: () => boolean
  include: () => void | Promise<void>
  /** A choice for the selected Match line (section 6.7). */
  canChoose: (choice: MatchChoice) => boolean
  choose: (choice: MatchChoice) => void | Promise<void>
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
      id: 'import.acceptSuggestion',
      label: 'command.import.accept_suggestion',
      shortcut: 'A',
      context: view,
      available: () => ops.canAcceptSuggestion(),
      run: () => ops.acceptSuggestion(),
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
    ...(
      [
        ['import.keepMine', '1', 'keep_mine', 'command.import.keep_mine'],
        ['import.useBank', '2', 'use_bank', 'command.import.use_bank'],
        ['import.notAMatch', '3', 'not_a_match', 'command.import.not_a_match'],
      ] as const
    ).map(([id, shortcut, choice, label]) =>
      defineCommand({
        id,
        label,
        shortcut,
        context: view,
        available: () => ops.canChoose(choice),
        run: () => ops.choose(choice),
      }),
    ),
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

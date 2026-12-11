import { defineCommand, type Command } from '@/commands/registry'
import type { SearchResultRowDto } from '@/api/generated/types'
import { otherAccounts } from './present'

/** What the search view's commands do; SearchView wires these to the route and its menus. */
export interface SearchOps {
  /** The selected result. */
  selected: () => SearchResultRowDto | null
  /** Clear filters has something to reset. */
  filterActive: () => boolean
  clearFilters: () => void
  closeMatches: () => boolean
  toggleCloseMatches: () => void
  focusText: () => void
  /**
   * Enter may open the selected result from here: the grid opens its own row on Enter, so the
   * command is for the palette and for focus elsewhere in the view.
   */
  canOpenFromFocus: () => boolean
  open: (row: SearchResultRowDto) => void
  /** One other account opens its register; several open a menu of them. */
  goToOther: (row: SearchResultRowDto, others: string[]) => void
  history: (row: SearchResultRowDto) => void
}

/** The search view's commands (FEAT-SEARCH, UX notes: Commands), in the `search` view. */
export function searchViewCommands(ops: SearchOps): Command[] {
  const view = 'view:search' as const
  return [
    defineCommand({
      id: 'search.clearFilters',
      label: 'command.search.clear_filters',
      context: view,
      group: 'view',
      available: ops.filterActive,
      run: ops.clearFilters,
    }),
    defineCommand({
      id: 'search.closeMatches',
      label: 'command.search.close_matches',
      context: view,
      group: 'view',
      available: () => true,
      run: ops.toggleCloseMatches,
    }),
    defineCommand({
      id: 'search.focusText',
      label: 'command.search.focus_text',
      shortcut: 'F',
      context: view,
      group: 'view',
      available: () => true,
      run: ops.focusText,
    }),
    defineCommand({
      id: 'searchResult.open',
      label: 'command.search_result.open',
      shortcut: 'Enter',
      context: view,
      group: 'view',
      available: () => ops.selected() !== null && ops.canOpenFromFocus(),
      run: () => {
        const row = ops.selected()
        if (row) ops.open(row)
      },
    }),
    defineCommand({
      id: 'searchResult.goToOther',
      label: 'command.search_result.go_to_other',
      shortcut: 'J',
      context: view,
      group: 'view',
      available: () => {
        const row = ops.selected()
        return row !== null && otherAccounts(row).length > 0
      },
      run: () => {
        const row = ops.selected()
        if (row) ops.goToOther(row, otherAccounts(row))
      },
    }),
    defineCommand({
      id: 'searchResult.history',
      label: 'command.search_result.history',
      context: view,
      group: 'view',
      available: () => ops.selected() !== null,
      run: () => {
        const row = ops.selected()
        if (row) ops.history(row)
      },
    }),
  ]
}

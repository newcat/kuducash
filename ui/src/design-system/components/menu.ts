/** An entry of KMenu or KContextMenu. */
export type MenuItem =
  | {
      id: string
      label: string
      shortcut?: string
      disabled?: boolean
      danger?: boolean
      /** A toggle (role `menuitemcheckbox`): its current state. */
      checked?: boolean
      run: () => void
    }
  | { separator: true }

export const isSeparator = (i: MenuItem): i is { separator: true } => 'separator' in i

/** An option of KCombobox. */
export interface ComboOption<T extends string> {
  value: T
  label: string
  group?: string
  depth?: number
  hint?: string
  disabled?: boolean
  /** Listed only when the search text matches it (e.g. hidden accounts, FEAT-REGISTER 5.2). */
  untilTyped?: boolean
  /**
   * Makes this a tree option (UX-DESIGN-SYSTEM 11): the ancestors' names joined with " › ",
   * "" at the top. A tree option's label is its own name.
   */
  path?: string
  /** A row for an ancestor that can't be chosen; listed only while nothing is typed. */
  heading?: boolean
}

/** "Expenses › Insurance › Liability", or the label when the option has no path. */
export function optionPath(o: { label: string; path?: string }): string {
  return o.path ? `${o.path} › ${o.label}` : o.label
}

/** An action listed after the options, such as "Create category 'Coffee'". */
export interface ComboAction {
  id: string
  label: string
}

/**
 * Keys an open list used (Enter to choose, Esc to close). They still bubble, because Reka
 * closes its layers on the document, so a row around the field checks this before it
 * saves or discards (M7b plan, Global Constraints).
 */
const listKeys = new WeakSet<Event>()

export function markListKey(e: Event): void {
  listKeys.add(e)
}

export function handledByOpenList(e: Event): boolean {
  return listKeys.has(e)
}

/** An entry of OMenu or OContextMenu. */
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

/** An option of OCombobox. */
export interface ComboOption<T extends string> {
  value: T
  label: string
  group?: string
  depth?: number
  hint?: string
  disabled?: boolean
}

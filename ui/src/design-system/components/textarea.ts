/** Pure rules of KTextarea's code variant (FEAT-PRICE-PROVIDERS 3.1, amendment 3). */

/** Inserts two spaces at the caret, replacing the selection. */
export function insertSpaces(
  value: string,
  selStart: number,
  selEnd: number,
): { value: string; caret: number } {
  const start = Math.min(selStart, selEnd)
  const end = Math.max(selStart, selEnd)
  return { value: `${value.slice(0, start)}  ${value.slice(end)}`, caret: start + 2 }
}

/** Whether the last key was `Escape`, which makes the next `Tab` leave the field. */
export type TabState = 'typing' | 'escaped'

export type TabAction = 'insert' | 'leave' | 'none'

/**
 * Tab inserts spaces so source can be indented; `Escape` then `Tab` (or `Shift+Tab`) leaves the
 * field, so the keyboard isn't trapped (WCAG 2.1.2). Any other key ends the Escape.
 */
export function nextTab(
  state: TabState,
  key: string,
  shift = false,
): { state: TabState; action: TabAction } {
  if (key === 'Escape') return { state: 'escaped', action: 'none' }
  if (key === 'Tab') {
    return { state: 'typing', action: state === 'escaped' || shift ? 'leave' : 'insert' }
  }
  return { state: 'typing', action: 'none' }
}

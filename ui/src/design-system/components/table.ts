import type { VNode } from 'vue'

/** A column of KTable. Cells come back as text or a node; numbers are decimal strings. */
export interface KColumn<Row> {
  id: string
  header: string
  cell: (row: Row) => string | VNode
  numeric?: boolean
  /** Opt-in (FEAT-SEARCH 4.6): the header is a button that emits the table's `sort` event. */
  sortable?: boolean
  /** A CSS width from a token, e.g. `var(--k-space-9)`; columns share the rest. */
  width?: string
  /**
   * The narrowest the column gets, from tokens. When the columns don't fit, the table
   * scrolls sideways instead of cutting their text (NFR-I18N-AC16, UX-PRINCIPLES-AC10).
   */
  minWidth?: string
}

/** Where a row was activated: the column and line double-clicked, or nulls for Enter. */
export interface ActivateAt {
  column: string | null
  line: number | null
}

/** The CSS grid template of a table's columns, shared by its rows and edit rows. */
export function columnTemplate(
  columns: readonly { width?: string | undefined; minWidth?: string | undefined }[],
): string {
  return columns
    .map((c) => c.width ?? (c.minWidth ? `minmax(${c.minWidth}, 1fr)` : 'minmax(0, 1fr)'))
    .join(' ')
}

export interface CellPosition {
  row: number
  col: number
}

/**
 * Where a grid key moves the active cell (UX-DESIGN-SYSTEM §11: arrows, Home and End,
 * Mod+Home and Mod+End, Page Up and Page Down). Returns null for keys it doesn't handle.
 */
export function moveCell(
  at: CellPosition,
  e: { key: string; ctrlKey?: boolean; metaKey?: boolean },
  size: { rows: number; cols: number; page: number },
): CellPosition | null {
  const mod = e.ctrlKey === true || e.metaKey === true
  const lastRow = Math.max(size.rows - 1, 0)
  const lastCol = Math.max(size.cols - 1, 0)
  const clampRow = (r: number) => Math.min(Math.max(r, 0), lastRow)
  switch (e.key) {
    case 'ArrowUp':
      return { ...at, row: clampRow(at.row - 1) }
    case 'ArrowDown':
      return { ...at, row: clampRow(at.row + 1) }
    case 'ArrowLeft':
      return { ...at, col: Math.max(at.col - 1, 0) }
    case 'ArrowRight':
      return { ...at, col: Math.min(at.col + 1, lastCol) }
    case 'Home':
      return mod ? { row: 0, col: 0 } : { ...at, col: 0 }
    case 'End':
      return mod ? { row: lastRow, col: lastCol } : { ...at, col: lastCol }
    case 'PageUp':
      return { ...at, row: clampRow(at.row - size.page) }
    case 'PageDown':
      return { ...at, row: clampRow(at.row + size.page) }
    default:
      return null
  }
}

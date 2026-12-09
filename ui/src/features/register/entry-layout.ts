import type { ColumnId } from './present'

/**
 * How an entry or edit row lays out its fields (FEAT-REGISTER 5.10): in the register's
 * columns, or wrapping with visible labels where there are no columns to align with.
 */
export type EntryLayout = 'columns' | 'stacked'

/** A CSS `grid-column` value, e.g. `3` or `5 / 7`. */
export type GridColumn = string

/**
 * Where an entry's parts sit in the register's column grid (FEAT-REGISTER 5.10, 7.2, 7.3).
 * Every value is a `grid-column`; `null` means the register has no such column.
 */
export interface EntryGrid {
  /** How many columns the register has. */
  count: number
  date: GridColumn
  number: GridColumn | null
  account: GridColumn | null
  description: GridColumn
  category: GridColumn
  /** The row's amount: Amount; Debit and Credit in expert mode; Shares for a security. */
  amount: GridColumn
  /** A security register's converted total (5.8), in its Value column. */
  value: GridColumn | null
  /** Second line, right-aligned with the amount: from after Category to the amount's end. */
  belowAmount: GridColumn
  /** A plain split line's amount (7.2): Amount, or Value for a security. */
  lineAmount: GridColumn
  /** The column after a line's amount, for its buttons; null when the amount is last. */
  trail: GridColumn | null
  /** Expert split lines (7.3). */
  action: GridColumn
  reconcile: GridColumn | null
  debit: GridColumn | null
  credit: GridColumn | null
  /** Debit and Credit together, for an expert line's amount in another commodity. */
  sides: GridColumn | null
  /** The column after Credit, for an expert line's remove button; null when Credit is last. */
  afterCredit: GridColumn | null
  /** The column after the amount, for the end of the second line's span. */
  amountEnd: GridColumn
}

export function entryGrid(columns: readonly ColumnId[]): EntryGrid {
  /** The 1-based grid line a column starts at, or null when the register lacks it. */
  const at = (id: ColumnId): number | null => {
    const i = columns.indexOf(id)
    return i < 0 ? null : i + 1
  }
  const col = (id: ColumnId): GridColumn | null => {
    const i = at(id)
    return i === null ? null : String(i)
  }
  const first = (...ids: ColumnId[]): number => {
    for (const id of ids) {
      const i = at(id)
      if (i !== null) return i
    }
    return 1
  }
  const debit = at('debit')
  const credit = at('credit')
  const security = at('shares') !== null
  const sides =
    debit !== null && credit !== null ? `${String(debit)} / ${String(credit + 1)}` : null

  const amount = security ? String(first('shares')) : (sides ?? String(first('amount', 'value')))
  const amountEnd = security
    ? first('shares') + 1
    : credit !== null
      ? credit + 1
      : first('amount', 'value') + 1
  const category = first('category')
  // A plain split line's amount: in the Amount column, or a security register's Value.
  const lineStart = first(security ? 'value' : 'amount', 'debit')
  const lineEnd = lineStart + 1

  return {
    count: columns.length,
    date: String(first('date')),
    number: col('number'),
    account: col('account'),
    description: String(first('description')),
    category: String(category),
    amount,
    value: security ? (col('value') ?? sides) : null,
    belowAmount: `${String(Math.min(category + 1, amountEnd - 1))} / ${String(amountEnd)}`,
    lineAmount: String(lineStart),
    trail: lineEnd <= columns.length ? String(lineEnd) : null,
    action: col('number') ?? String(first('date')),
    reconcile: col('status'),
    debit: debit === null ? null : String(debit),
    credit: credit === null ? null : String(credit),
    sides,
    afterCredit: credit !== null && credit < columns.length ? String(credit + 1) : null,
    amountEnd: String(amountEnd),
  }
}

/** The style that puts a part in its column and row, in the columns layout only. */
export function place(
  layout: EntryLayout,
  column: GridColumn | null,
  row: number,
): Record<string, string> {
  if (layout !== 'columns' || column === null) return {}
  return { gridColumn: column, gridRow: String(row) }
}

import type { AggregateValuationDto } from '@/api/generated/types'

/**
 * What ReportTable shows. A cell is the core's value (with its warning icon), or a plain string
 * such as a share. Rows of a tree carry `level` for `aria-level` and an indent.
 */
export type ReportCell = AggregateValuationDto | string | null

export interface ReportRow {
  id: string
  label: string
  /** Depth in a tree, from 1. */
  level?: number
  /** A group or total row. */
  strong?: boolean
  cells: readonly ReportCell[]
  /** A note beside the value of the cell at the same index, e.g. "more refunds than spending". */
  notes?: readonly (string | null)[]
}

export interface ReportSection {
  id: string
  /** A heading row above the section, e.g. "Balance sheet on 31 Dec 2026". */
  heading?: string
  rows: readonly ReportRow[]
}

/**
 * A tree section: for each group (a class) its total row, then the accounts of that class in the
 * core's order, indented by their depth. `rows` are the core's rows, `cell` picks a row's value.
 */
export function treeRows<R extends { account: string; depth: number }>(
  groups: readonly { cls: string; name: string; total: ReportCell }[],
  rows: readonly R[],
  accountById: ReadonlyMap<string, { name: string; class: string }>,
  cell: (row: R) => ReportCell,
): ReportRow[] {
  const out: ReportRow[] = []
  for (const g of groups) {
    out.push({ id: `group-${g.cls}`, label: g.name, level: 1, strong: true, cells: [g.total] })
    for (const row of rows) {
      const account = accountById.get(row.account)
      if (account?.class !== g.cls) continue
      out.push({ id: row.account, label: account.name, level: row.depth + 2, cells: [cell(row)] })
    }
  }
  return out
}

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
}

export interface ReportSection {
  id: string
  /** A heading row above the section, e.g. "Balance sheet on 31 Dec 2026". */
  heading?: string
  rows: readonly ReportRow[]
}

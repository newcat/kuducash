import type { DecimalText } from '@/api/generated/types'

export interface ColumnSeries {
  name: string
  /** The chart colour number, 1 to 8: `--k-color-chart-<n>`. */
  colour: number
  /** One value per bucket; already at least zero when stacked. */
  values: readonly DecimalText[]
}

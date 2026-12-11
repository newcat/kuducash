import type { AggregateValuationDto } from '@/api/generated/types'

export interface LineSeries {
  name: string
  /** One value per bucket. */
  values: readonly AggregateValuationDto[]
  emphasis: boolean
  /** A CSS colour, normally a design token such as `var(--o-color-chart-1)`. */
  tone: string
}
/** What the tooltip of one bucket says; `marker` puts the warning icon before a line. */
export interface LineTip {
  title: string
  lines: readonly { text: string; marker: boolean }[]
}

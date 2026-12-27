import type { AggregateValuationDto } from '@/api/generated/types'

export interface LineSeries {
  name: string
  /** One value per bucket. */
  values: readonly AggregateValuationDto[]
  emphasis: boolean
  /** A CSS colour, normally a design token such as `var(--k-color-chart-1)`. */
  tone: string
}
/** A tooltip line; `marker` gives it the warning icon. */
export interface TipLine {
  /** The whole line in one text, as a screen reader hears it. */
  text: string
  marker: boolean
  /** The line's parts, when it has them: the tooltip then sets them in columns. */
  name?: string
  amount?: string
  /** What the marker means, e.g. "The price is from Nov 20, 2026." */
  note?: string
}
/** What the tooltip of one bucket says. */
export interface LineTip {
  title: string
  lines: readonly TipLine[]
}

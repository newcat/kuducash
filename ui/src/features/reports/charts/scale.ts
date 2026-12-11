/**
 * Chart geometry, not accounting (decision 13). Amounts arrive as decimal strings and stay
 * decimals while the domain and the nice ticks are worked out; `Decimal#toNumber()` is called
 * only on the final pixel coordinate, which is a position on screen and never an amount.
 */
import Decimal from 'decimal.js'
import type { DecimalText } from '@/api/generated/types'

/** The mantissas an axis step may have: 1, 2, 2.5 or 5 times a power of ten (decision 13). */
const STEPS = [1, 2, 2.5, 5, 10].map((s) => new Decimal(s))
const WANTED_INTERVALS = 5

export interface LinearScale {
  /** The vertical pixel of a value: 0 at the top of the plot, `px` at the bottom edge. */
  y(v: DecimalText): number
  /** The axis ticks, ascending, from the domain's lowest to its highest. */
  ticks: DecimalText[]
}

function niceStep(range: Decimal): Decimal {
  const raw = range.div(WANTED_INTERVALS)
  const unit = Decimal.pow(10, raw.e)
  const mantissa = raw.div(unit)
  const step = STEPS.find((s) => s.gte(mantissa)) ?? STEPS[STEPS.length - 1]
  return (step as Decimal).mul(unit)
}

/**
 * A linear scale for `values` over `px` pixels. Zero is always in the domain, so bars start
 * at the baseline; the domain is stretched to whole steps of a nice size.
 */
export function linearScale(values: readonly DecimalText[], px: number): LinearScale {
  let lo = new Decimal(0)
  let hi = new Decimal(0)
  for (const v of values) {
    const d = new Decimal(v)
    if (d.lt(lo)) lo = d
    if (d.gt(hi)) hi = d
  }
  if (lo.eq(hi)) hi = new Decimal(1)
  const step = niceStep(hi.minus(lo))
  const min = lo.div(step).floor().mul(step)
  const max = hi.div(step).ceil().mul(step)
  const ticks: DecimalText[] = []
  for (let t = min; t.lte(max); t = t.plus(step)) ticks.push(t.toFixed())
  const span = max.minus(min)
  return {
    y: (v) => new Decimal(px).minus(new Decimal(v).minus(min).div(span).mul(px)).toNumber(),
    ticks,
  }
}

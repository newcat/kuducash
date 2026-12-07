import type { FormatContext } from '../context'
import { numberFormat } from './cache'

/**
 * A wait in words: "1 second", "45 seconds", "3 minutes" (rounded up). For countdowns such
 * as "Try again in {time}." (FEAT-UNLOCK 6.2).
 */
export function formatDuration(seconds: number, ctx: FormatContext): string {
  const s = Math.max(0, Math.ceil(seconds))
  if (s < 60) {
    return numberFormat(ctx.language, {
      style: 'unit',
      unit: 'second',
      unitDisplay: 'long',
    }).format(s)
  }
  return numberFormat(ctx.language, { style: 'unit', unit: 'minute', unitDisplay: 'long' }).format(
    Math.ceil(s / 60),
  )
}

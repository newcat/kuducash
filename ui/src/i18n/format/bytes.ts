import type { FormatContext } from '../context'
import { numberFormat } from './cache'

/** A size for people: "850 kB", "12.5 MB", "1.2 GB" (decimal units, one decimal at most). */
export function formatBytes(bytes: number, ctx: FormatContext): string {
  const units = [
    ['gigabyte', 1e9],
    ['megabyte', 1e6],
    ['kilobyte', 1e3],
  ] as const
  for (const [unit, size] of units) {
    if (bytes >= size) {
      return numberFormat(ctx.language, {
        style: 'unit',
        unit,
        unitDisplay: 'short',
        maximumFractionDigits: 1,
      }).format(bytes / size)
    }
  }
  return numberFormat(ctx.language, { style: 'unit', unit: 'byte', unitDisplay: 'short' }).format(
    bytes,
  )
}

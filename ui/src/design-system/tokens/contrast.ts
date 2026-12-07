/**
 * WCAG 2.x contrast of two sRGB hex colours. Colour isn't money: this is the one place
 * in the UI where floating-point maths is fine (CLAUDE.md §5.4 is about amounts).
 */
function channel(hex: string, i: number): number {
  // eslint-disable-next-line no-restricted-syntax -- a hex colour channel, not an amount
  const v = Number.parseInt(hex.slice(1 + 2 * i, 3 + 2 * i), 16) / 255
  return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4
}

export function luminance(hex: string): number {
  return 0.2126 * channel(hex, 0) + 0.7152 * channel(hex, 1) + 0.0722 * channel(hex, 2)
}

export function contrast(a: string, b: string): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x) as [number, number]
  return (hi + 0.05) / (lo + 0.05)
}

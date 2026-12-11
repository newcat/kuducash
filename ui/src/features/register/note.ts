/**
 * What a register row shows of the transaction's note (FEAT-REGISTER 3.1): its first
 * non-empty line, trimmed, and whether more text follows (then the row ends it in "…").
 * `null` when there is no note or only blanks.
 */
export function notePreview(notes: string | null): { first: string; more: boolean } | null {
  const lines = (notes ?? '')
    .split('\n')
    .map((l) => l.trim())
    .filter((l) => l !== '')
  const first = lines[0]
  return first === undefined ? null : { first, more: lines.length > 1 }
}

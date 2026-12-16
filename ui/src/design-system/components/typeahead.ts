/**
 * Typeahead on a closed list, as Reka does it for the options it has mounted (KSelect mounts
 * them only while open). Returns the index of the option to choose, or undefined to keep the
 * current one.
 *
 * A repeated letter ("mmm") cycles through the options starting with it. One letter skips the
 * current option, so the choice moves on; a longer search keeps it while it still matches.
 */
export function nextTypeaheadMatch(
  labels: readonly string[],
  current: number,
  search: string,
): number | undefined {
  const repeated = search.length > 1 && Array.from(search).every((c) => c === search[0])
  const needle = (repeated ? search.slice(0, 1) : search).toLowerCase()
  const start = Math.max(current, 0)
  for (let step = 0; step < labels.length; step++) {
    const i = (start + step) % labels.length
    if (needle.length === 1 && i === current) continue
    if (labels[i]?.toLowerCase().startsWith(needle) === true) return i === current ? undefined : i
  }
  return undefined
}

/** A function that runs `ms` after its last call, with that call's arguments. */
export interface Debounced<A extends unknown[]> {
  (...args: A): void
  /** Drops the pending call, e.g. on unmount. */
  cancel(): void
  /** Runs the pending call now, if there is one, and says whether there was. */
  flush(): boolean
}

/**
 * Debounces `fn` by `ms` (NFR-PERFORMANCE 3.4). Every debounce in the UI goes through here, so
 * tests can replace it with one they control instead of waiting on the clock (NFR-PERFORMANCE 4.1).
 */
export function debounce<A extends unknown[]>(fn: (...args: A) => void, ms: number): Debounced<A> {
  let timer: ReturnType<typeof setTimeout> | null = null
  let pending: A | null = null
  const run = () => {
    const args = pending
    d.cancel()
    if (args !== null) fn(...args)
  }
  const d = (...args: A) => {
    if (timer !== null) clearTimeout(timer)
    pending = args
    timer = setTimeout(run, ms)
  }
  d.cancel = () => {
    if (timer !== null) clearTimeout(timer)
    timer = null
    pending = null
  }
  d.flush = () => {
    if (pending === null) return false
    run()
    return true
  }
  return d
}

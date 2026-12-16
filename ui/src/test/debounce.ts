import type { Debounced } from '@/lib/debounce'

/**
 * The debounce tests use instead of the real one (src/test/setup.ts): a call waits until the
 * test flushes, not for a delay, so typing "rewe" in one go still makes one call and no test
 * depends on how fast the machine is (NFR-PERFORMANCE 4.1). Each test action flushes first
 * (setup.ts), and `settle` does.
 */
const pending = new Set<() => boolean>()

export function testDebounce<A extends unknown[]>(fn: (...args: A) => void): Debounced<A> {
  let args: A | null = null
  const d = (...a: A) => {
    args = a
    pending.add(d.flush)
  }
  d.cancel = () => {
    args = null
    pending.delete(d.flush)
  }
  d.flush = () => {
    const a = args
    d.cancel()
    if (a === null) return false
    fn(...a)
    return true
  }
  return d
}

/** Runs every pending debounced call, as if each pause had ended; true if any ran. */
export function flushDebounced(): boolean {
  let ran = false
  for (const run of [...pending]) ran = run() || ran
  return ran
}

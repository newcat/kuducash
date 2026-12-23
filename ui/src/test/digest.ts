/**
 * Digests still running (src/test/setup.ts). `crypto.subtle` works on a background thread, so
 * how many macrotasks a digest takes depends on how busy the machine is; `settle` waits for
 * the digest itself instead (NFR-PERFORMANCE 4.1).
 */
const running = new Set<Promise<unknown>>()

/** Makes every `crypto.subtle.digest` call known to `digestsSettled`. */
export function trackDigests(): void {
  const digest = crypto.subtle.digest.bind(crypto.subtle)
  crypto.subtle.digest = (...args) => {
    const result = digest(...args)
    // Never rejects: a failed digest is its caller's to handle.
    const ended = result.then(
      () => undefined,
      () => undefined,
    )
    running.add(ended)
    void ended.then(() => running.delete(ended))
    return result
  }
}

/** Waits for the digests running now; true if there were any. */
export async function digestsSettled(): Promise<boolean> {
  if (running.size === 0) return false
  await Promise.all(running)
  return true
}

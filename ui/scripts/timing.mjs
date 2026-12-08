/**
 * Lines of test code that wait a fixed time or give a test its own time limit
 * (NFR-PERFORMANCE 4.1): either makes a test pass or fail by how fast the machine is.
 * A zero-delay `setTimeout` is one turn of the event loop, not a wait. Fake-timer calls
 * (`vi.advanceTimersByTime`) move a clock the test controls and are fine.
 *
 * @param {string} code
 * @returns {number[]} 1-based line numbers
 */
export function timedWaits(code) {
  const sleep = /setTimeout\(\s*\w+\s*,\s*[1-9][\d_]*\s*\)/
  const limit = /\}\s*,\s*[\d_]{3,}\s*\)\s*;?\s*$/
  return code
    .split('\n')
    .flatMap((line, i) => (sleep.test(line) || limit.test(line) ? [i + 1] : []))
}

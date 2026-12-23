/** Helpers for any mounted UI test: letting work finish, and the layout jsdom lacks. */
import { flushPromises } from '@vue/test-utils'
import { vi } from 'vitest'
import { flushDebounced } from './debounce'
import { digestsSettled } from './digest'

/** More rounds than any UI needs to settle: beyond this, something keeps changing it. */
const MAX_ROUNDS = 50

/**
 * Lets the UI settle: runs pending debounced calls, lazy imports, digests, promises (queries,
 * the mock client's answers) and the next macrotask (timeouts of 0, animation frames,
 * src/test/setup.ts) in rounds, until a round changes nothing in the DOM, runs no debounced
 * call and waits for no digest.
 *
 * Calls still pending at that point stay pending: some tests hold an answer back on purpose.
 */
export async function settle(): Promise<void> {
  for (let round = 0; round < MAX_ROUNDS; round++) {
    const ranDebounced = flushDebounced()
    const observer = new MutationObserver(() => undefined)
    observer.observe(document, {
      subtree: true,
      childList: true,
      attributes: true,
      characterData: true,
    })
    await vi.dynamicImportSettled()
    await flushPromises()
    await new Promise((r) => setTimeout(r, 0))
    // Last, so that a digest started in this round is waited for too.
    const ranDigest = await digestsSettled()
    const changed = observer.takeRecords().length > 0
    observer.disconnect()
    if (!ranDebounced && !ranDigest && !changed) return
  }
  throw new Error(`The UI was still changing after ${String(MAX_ROUNDS)} rounds of settle()`)
}

/**
 * jsdom has no layout: virtualised lists (the account tree) measure their scroller as 0 px and
 * render nothing. This gives every element a 640 px tall box until `restore` is called.
 */
export function stubLayout(height = 640): () => void {
  const rect = vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockReturnValue({
    x: 0,
    y: 0,
    top: 0,
    left: 0,
    bottom: height,
    right: 260,
    width: 260,
    height,
    toJSON: () => ({}),
  })
  const offset = vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockReturnValue(height)
  const offsetW = vi.spyOn(HTMLElement.prototype, 'offsetWidth', 'get').mockReturnValue(260)
  const client = vi.spyOn(Element.prototype, 'clientHeight', 'get').mockReturnValue(height)
  const scroll = vi.spyOn(Element.prototype, 'scrollHeight', 'get').mockReturnValue(height)
  return () => {
    client.mockRestore()
    scroll.mockRestore()
    rect.mockRestore()
    offset.mockRestore()
    offsetW.mockRestore()
  }
}

/**
 * Sets the clock to `at` until `vi.useRealTimers()`, for tests whose fixtures are relative to
 * now ("5 minutes ago" is today only away from midnight). Only `Date` is faked; timers run as
 * usual. `Date.now` still moves forward on every read, as src/test/setup.ts makes the real one
 * do: Vue drops an event stamped no later than its listener was attached.
 */
export function setClock(at: Date): void {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(at)
  const fakeNow = Date.now.bind(Date)
  let last = 0
  Date.now = () => (last = Math.max(last + 0.001, fakeNow()))
}

/** An answer a test holds back, to give or refuse when it says so. */
export function held<T>() {
  let resolve!: (value: T) => void
  let reject!: (error: unknown) => void
  const promise = new Promise<T>((yes, no) => {
    resolve = yes
    reject = no
  })
  return { promise, resolve, reject }
}

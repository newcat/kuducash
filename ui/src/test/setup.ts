import { vi } from 'vitest'
import { trackDigests } from './digest'

// jsdom lacks a few layout and pointer APIs that Reka UI calls.
if (typeof window !== 'undefined') {
  const proto = Element.prototype as unknown as Record<string, unknown>
  const missing: Record<string, () => unknown> = {
    scrollIntoView: () => undefined,
    hasPointerCapture: () => false,
    releasePointerCapture: () => undefined,
    setPointerCapture: () => undefined,
  }
  for (const [name, fn] of Object.entries(missing)) if (!(name in proto)) proto[name] = fn
  // jsdom has no layout, so scrollTop is always 0; keep what was set.
  const offsets = new WeakMap<Element, { top: number; left: number }>()
  const offset = (el: Element) => offsets.get(el) ?? { top: 0, left: 0 }
  Object.defineProperty(Element.prototype, 'scrollTop', {
    configurable: true,
    get(this: Element) {
      return offset(this).top
    },
    set(this: Element, top: number) {
      offsets.set(this, { ...offset(this), top })
    },
  })
  Object.defineProperty(Element.prototype, 'scrollLeft', {
    configurable: true,
    get(this: Element) {
      return offset(this).left
    },
    set(this: Element, left: number) {
      offsets.set(this, { ...offset(this), left })
    },
  })
  // Scrolling moves scrollTop and fires `scroll`, as in a browser (virtualised lists rely on it).
  proto.scrollTo = function scrollTo(this: Element, a?: ScrollToOptions | number, b?: number) {
    const top = typeof a === 'number' ? b : a?.top
    const left = typeof a === 'number' ? a : a?.left
    if (top !== undefined) this.scrollTop = top
    if (left !== undefined) this.scrollLeft = left
    this.dispatchEvent(new Event('scroll'))
  }
  // The router's scrollBehavior scrolls the window. jsdom's window.scrollTo does nothing but
  // log "Not implemented", once per navigation; jsdom has no layout, so a no-op is as good.
  window.scrollTo = () => undefined
  if (!('ResizeObserver' in globalThis)) {
    Object.assign(globalThis, {
      ResizeObserver: class {
        observe() {}
        unobserve() {}
        disconnect() {}
      },
    })
  }
  // Floating UI watches anchors with it once elements have a size (stubLayout).
  if (!('IntersectionObserver' in globalThis)) {
    Object.assign(globalThis, {
      IntersectionObserver: class {
        observe() {}
        unobserve() {}
        disconnect() {}
        takeRecords() {
          return []
        }
      },
    })
  }
}

// Debounced calls wait for the test, not for a delay (src/test/debounce.ts, NFR-PERFORMANCE
// 4.1). A pause is any point between two test actions: each user-event call, `findBy…`,
// `waitFor` and `settle` first ends the pauses of the calls before it, so typing "rewe" in one
// call is still one pause.
vi.mock('@/lib/debounce', async () => ({ debounce: (await import('./debounce')).testDebounce }))

// `settle` waits for digests, which run on a background thread (src/test/digest.ts).
trackDigests()

// Testing Library only matters with a DOM: tests in the node environment don't load it.
if (typeof window !== 'undefined') {
  const { configure } = await import('@testing-library/vue')
  const { flushDebounced } = await import('./debounce')
  configure({
    // `findBy…` and `waitFor` give up after 1 s by default. With many whole-shell tests running
    // in parallel workers, a busy machine can take longer for a menu or dialog to mount; 5 s
    // keeps those waits about behaviour, not about how loaded the machine is (M7b).
    asyncUtilTimeout: 5000,
    asyncWrapper: (cb: () => Promise<unknown>) => {
      flushDebounced()
      return cb()
    },
  })
}

// Nothing in a test may hinge on how fast the machine is (NFR-PERFORMANCE 4.1):
// - jsdom's animation frames are ~16 ms timers, so whether one has run by the end of `settle`
//   depends on load. Here a frame is the next macrotask, ordered like every other one.
// - Vue drops a bubbling event stamped (Date.now) no later than its listener was attached.
//   A test fires events within the same millisecond as the render that attached the listener,
//   and some machines (WSL2 among them) step the wall clock back by up to a second, so events
//   were lost at random. Tests read a wall clock that moves forward on every read (by a
//   microsecond when the real one stands still or steps back).
{
  globalThis.requestAnimationFrame = (cb: FrameRequestCallback): number =>
    setTimeout(() => {
      cb(performance.now())
    }, 0) as unknown as number
  globalThis.cancelAnimationFrame = (id: number): void => {
    clearTimeout(id)
  }
  const realNow = Date.now.bind(Date)
  let last = 0
  Date.now = () => (last = Math.max(last + 0.001, realNow()))
}

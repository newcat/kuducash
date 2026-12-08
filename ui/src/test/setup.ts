import { configure } from '@testing-library/vue'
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

// `findBy…` and `waitFor` give up after 1 s by default. With many whole-shell tests running in
// parallel workers, a busy machine can take longer for a menu or dialog to mount; 5 s keeps
// those waits about behaviour, not about how loaded the machine is (M7b).
configure({ asyncUtilTimeout: 5000 })

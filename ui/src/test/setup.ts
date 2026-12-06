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
  if (!('ResizeObserver' in globalThis)) {
    Object.assign(globalThis, {
      ResizeObserver: class {
        observe() {}
        unobserve() {}
        disconnect() {}
      },
    })
  }
}

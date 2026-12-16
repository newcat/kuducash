/** Helpers for any mounted UI test: letting work finish, and the layout jsdom lacks. */
import { flushPromises } from '@vue/test-utils'
import { vi } from 'vitest'
import { flushDebounced } from './debounce'

/** Lets lazy routes, queries and microtasks finish. */
export async function settle(): Promise<void> {
  for (let i = 0; i < 6; i++) {
    flushDebounced()
    await vi.dynamicImportSettled()
    await flushPromises()
    await new Promise((r) => setTimeout(r, 0))
  }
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

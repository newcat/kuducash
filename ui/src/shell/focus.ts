/** Focus after navigation (UX-APP-SHELL 10.2). */

/** Focuses the view's `h1`, which has `tabindex="-1"`. */
export function focusViewHeading(): void {
  document.querySelector<HTMLElement>('main h1')?.focus()
}

// Elements are re-created when a view comes back, so the focused element is remembered by
// its position in the document rather than by reference.
const remembered = new Map<string, string>()

function pathOf(el: Element): string {
  const parts: string[] = []
  for (let e: Element | null = el; e && e !== document.body; e = e.parentElement) {
    if (e.id) {
      parts.unshift(`[id="${e.id.replace(/["\\]/g, '\\$&')}"]`)
      break
    }
    const parent: Element | null = e.parentElement
    const index = parent ? [...parent.children].indexOf(e) + 1 : 1
    parts.unshift(`${e.tagName.toLowerCase()}:nth-child(${String(index)})`)
  }
  return parts.join(' > ')
}

export function rememberFocus(routeKey: string): void {
  const el = document.activeElement
  if (!el || el === document.body) {
    remembered.delete(routeKey)
    return
  }
  remembered.set(routeKey, pathOf(el))
}

/** Focuses the element remembered for `routeKey`; false when there is none or it's gone. */
export function restoreFocus(routeKey: string): boolean {
  const path = remembered.get(routeKey)
  if (!path) return false
  const el = document.querySelector<HTMLElement>(path.startsWith('[id=') ? path : `body > ${path}`)
  if (!el) return false
  el.focus()
  return document.activeElement === el
}

type FocusRequest =
  | { kind: 'heading' }
  | { kind: 'restore'; key: string }
  /** A URL fragment: the element with that id, e.g. a settings section's heading. */
  | { kind: 'anchor'; id: string }
let pending: FocusRequest | null = null

/** Asks for focus once the view's heading exists: the heading, or the remembered element. */
export function requestFocus(request: FocusRequest): void {
  pending = request
  applyFocusRequest()
}

/** Carries out a pending request when the main area has its h1; called again as views mount. */
export function applyFocusRequest(): void {
  if (!pending || !document.querySelector('main h1')) return
  const request = pending
  pending = null
  if (request.kind === 'restore' && restoreFocus(request.key)) return
  if (request.kind === 'anchor') {
    const el = document.getElementById(request.id)
    el?.focus()
    if (el && document.activeElement === el) return
  }
  focusViewHeading()
}

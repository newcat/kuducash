import type { MessageKey } from '@/i18n/msg'
import type { Platform } from '@/platform/platform'
import type { usePrefsStore } from '@/stores/prefs'
import type { useCommandRegistry } from './registry'
import {
  isSingleKey,
  matches,
  parseShortcut,
  RESERVED_EXCEPTIONS,
  RESERVED_WEB,
  type Chord,
} from './shortcuts'

const SEQUENCE_MS = 1000

// Editable targets (UX-APP-SHELL 7.1.2): fields, and widgets with their own typeahead.
const EDITABLE =
  'input, textarea, select, [contenteditable]:not([contenteditable="false"]), [role="combobox"], [role="textbox"], [role="spinbutton"], [role="listbox"], [role="menu"]'

function isEditable(target: EventTarget | null): boolean {
  return target instanceof Element && target.closest(EDITABLE) !== null
}

// Widgets whose letters are typeahead but whose Mod and function keys are the shell's.
const TYPEAHEAD = '[role="tree"]'

function isTypeahead(target: EventTarget | null): boolean {
  return target instanceof Element && target.closest(TYPEAHEAD) !== null
}

const RESERVED = RESERVED_WEB.filter((s) => !RESERVED_EXCEPTIONS.includes(s)).map(
  (s) => parseShortcut(s)[0] as Chord,
)

/** Whether the event is a browser-reserved shortcut that web mode leaves alone (7.4). */
export function isReservedInWeb(e: KeyboardEvent, isMac: boolean): boolean {
  return RESERVED.some((c) => matches(c, e, isMac))
}

const REGIONS = ['sidebar', 'main', 'toasts']

function regionElements(): HTMLElement[] {
  return REGIONS.flatMap((name) => {
    const el = document.querySelector<HTMLElement>(`[data-region="${name}"]`)
    // The toast region counts only while it shows toasts.
    if (!el || (name === 'toasts' && el.querySelector('li') === null)) return []
    return [el]
  })
}

/**
 * Moves focus to the next or previous region (UX-APP-SHELL 7.2): sidebar, main, toasts. Web
 * mode leaves the press that would leave the last (or first) region to the browser, which
 * moves to its own chrome (7.4 note); desktop wraps. Returns whether it moved focus.
 */
export function cycleRegion(backwards: boolean, mode: Platform['mode']): boolean {
  const regions = regionElements()
  if (regions.length === 0) return false
  // The toast region sits inside main: the innermost (last) region holding focus wins.
  const current = regions.findLastIndex((r) => r.contains(document.activeElement))
  let next: number
  if (current === -1) next = backwards ? regions.length - 1 : 0
  else next = current + (backwards ? -1 : 1)
  if (next < 0 || next >= regions.length) {
    if (mode === 'web') return false
    next = (next + regions.length) % regions.length
  }
  const region = regions[next] as HTMLElement
  if (!region.hasAttribute('tabindex')) region.setAttribute('tabindex', '-1')
  region.focus()
  return true
}

/** The shell's keyboard handling (UX-APP-SHELL 7.1). Returns the function that removes it. */
export function installKeyboard(opts: {
  registry: ReturnType<typeof useCommandRegistry>
  platform: Platform
  prefs: ReturnType<typeof usePrefsStore>
  currentView: () => string | null
  /** Shows why a command whose shortcut was pressed is unavailable. */
  explain?: (key: MessageKey) => void
}): () => void {
  const { registry, platform, prefs } = opts
  let pending: { chord: Chord; at: number } | null = null

  const run = (e: KeyboardEvent, id: string, action: () => void | Promise<void>) => {
    if (id === 'region.next' || id === 'region.previous') {
      if (cycleRegion(id === 'region.previous', platform.mode)) e.preventDefault()
      return
    }
    e.preventDefault()
    void action()
  }

  const onKeydown = (e: KeyboardEvent) => {
    if (e.isComposing || e.key === 'Process' || ['Shift', 'Control', 'Alt', 'Meta'].includes(e.key))
      return
    const editable = isEditable(e.target)
    const letters = !editable && !isTypeahead(e.target)
    const singleKeys = prefs.prefs.singleKeyShortcuts
    const commands = registry.inContext(opts.currentView())
    const shortcuts = commands.flatMap((c) =>
      registry.shortcutsFor(c, platform).map((s) => ({ c, s })),
    )

    const previous = pending
    pending = null
    if (previous && Date.now() - previous.at <= SEQUENCE_MS && letters && singleKeys) {
      for (const { c, s } of shortcuts) {
        const [first, second] = s
        if (
          s.length === 2 &&
          first &&
          second &&
          sameChord(first, previous.chord) &&
          matches(second, e, platform.isMac)
        ) {
          if (c.available()) run(e, c.id, () => c.run())
          return
        }
      }
    }

    if (platform.mode === 'web' && isReservedInWeb(e, platform.isMac)) return

    for (const { c, s } of shortcuts) {
      const [chord] = s
      if (s.length !== 1 || !chord || !matches(chord, e, platform.isMac)) continue
      // In a field only Mod+K reaches the shell; Mod+Z and the rest belong to the field.
      if (editable && c.id !== 'palette.open') continue
      if (isSingleKey(s) && (!singleKeys || !letters)) continue
      if (!c.available()) {
        const reason = c.unavailableReason?.() ?? null
        if (reason === null) continue
        e.preventDefault()
        opts.explain?.(reason)
        return
      }
      run(e, c.id, () => c.run())
      return
    }

    if (letters && singleKeys) {
      const starts = shortcuts.some(
        ({ s }) => s.length === 2 && s[0] && matches(s[0], e, platform.isMac),
      )
      if (starts) pending = { chord: chordOf(e), at: Date.now() }
    }
  }
  window.addEventListener('keydown', onKeydown, { capture: true })
  return () => {
    window.removeEventListener('keydown', onKeydown, { capture: true })
  }
}

function chordOf(e: KeyboardEvent): Chord {
  return {
    mod: false,
    ctrl: e.ctrlKey,
    alt: e.altKey,
    shift: e.shiftKey,
    meta: e.metaKey,
    key: e.key.length === 1 ? e.key.toLowerCase() : e.key,
  }
}

function sameChord(a: Chord, b: Chord): boolean {
  return a.key === b.key && !b.ctrl && !b.alt && !b.meta && !a.ctrl && !a.alt && !a.meta && !a.mod
}

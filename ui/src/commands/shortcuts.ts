/**
 * Shortcut strings (UX-APP-SHELL 7): `Mod+Shift+L`, `Ctrl+Y`, `Alt+ArrowLeft`, `F6`, `?`,
 * and sequences such as `G O`. `Mod` is Cmd on macOS and Ctrl elsewhere; `Cmd` is the
 * Command (Meta) key itself.
 */
export interface Chord {
  mod: boolean
  ctrl: boolean
  alt: boolean
  shift: boolean
  meta: boolean
  /** Lower case for letters; `KeyboardEvent.key` names otherwise. */
  key: string
}
export type Shortcut = readonly Chord[]

function parseChord(text: string): Chord {
  // `Mod++` ends in the key `+`.
  const parts = text.endsWith('++') ? [...text.slice(0, -2).split('+'), '+'] : text.split('+')
  const named = parts.pop() ?? ''
  // `Space` names the key whose `KeyboardEvent.key` is a space.
  const key = named === 'Space' ? ' ' : named
  const has = (m: string) => parts.includes(m)
  return {
    mod: has('Mod'),
    ctrl: has('Ctrl'),
    alt: has('Alt'),
    shift: has('Shift'),
    meta: has('Cmd'),
    key: key.length === 1 ? key.toLowerCase() : key,
  }
}

export function parseShortcut(s: string): Shortcut {
  return s.split(' ').filter(Boolean).map(parseChord)
}

const isLetter = (k: string) => k.length === 1 && k.toLowerCase() !== k.toUpperCase()

export function matches(chord: Chord, e: KeyboardEvent, isMac: boolean): boolean {
  const key = e.key.length === 1 ? e.key.toLowerCase() : e.key
  if (key !== chord.key) return false
  const ctrl = chord.ctrl || (chord.mod && !isMac)
  const meta = chord.meta || (chord.mod && isMac)
  if (e.ctrlKey !== ctrl || e.metaKey !== meta || e.altKey !== chord.alt) return false
  // A symbol such as `?` or `+` needs Shift on many layouts, so Shift only counts for
  // letters and named keys.
  const symbol = chord.key.length === 1 && !isLetter(chord.key)
  return symbol || e.shiftKey === chord.shift
}

/** Single-key shortcuts (and sequences of them) can be turned off (WCAG 2.2 SC 2.1.4). */
export function isSingleKey(s: Shortcut): boolean {
  return s.every((c) => !c.mod && !c.ctrl && !c.alt && !c.meta && c.key.length === 1)
}

const NAMES: Record<string, string> = {
  ArrowUp: '↑',
  ArrowDown: '↓',
  ArrowLeft: '←',
  ArrowRight: '→',
  Escape: 'Esc',
  ' ': 'Space',
}

/** The keys of a shortcut as shown to a reader, one entry per key. */
export function formatShortcut(s: Shortcut, isMac: boolean): string[] {
  return s.flatMap((c) => {
    const keys: string[] = []
    if (c.ctrl) keys.push(isMac ? '⌃' : 'Ctrl')
    if (c.mod) keys.push(isMac ? '⌘' : 'Ctrl')
    if (c.meta) keys.push(isMac ? '⌘' : 'Meta')
    if (c.alt) keys.push(isMac ? '⌥' : 'Alt')
    if (c.shift) keys.push(isMac ? '⇧' : 'Shift')
    keys.push(NAMES[c.key] ?? (c.key.length === 1 ? c.key.toUpperCase() : c.key))
    return keys
  })
}

/** A normalised form for comparing shortcuts on one platform. */
export function normalise(s: Shortcut, isMac: boolean): string {
  return s
    .map((c) => {
      const ctrl = c.ctrl || (c.mod && !isMac)
      const meta = c.meta || (c.mod && isMac)
      return [ctrl && 'C', meta && 'M', c.alt && 'A', c.shift && 'S', c.key]
        .filter(Boolean)
        .join('+')
    })
    .join(' ')
}

const digits = Array.from({ length: 9 }, (_, i) => `Mod+${String(i + 1)}`)

/**
 * Browser-reserved shortcuts (UX-APP-SHELL 7.4), every row. KuduCash binds none of them in web
 * mode, except `Mod+K` and the region cycling of `F6` (both explained in the spec's notes).
 * `Mod+Y` is `Cmd+Y` here: on Windows and Linux `Ctrl+Y` stays Redo (spec note).
 */
export const RESERVED_WEB: readonly string[] = [
  'Mod+T',
  'Mod+Shift+T',
  'Mod+N',
  'Mod+Shift+N',
  'Mod+W',
  'Mod+Shift+W',
  'Mod+Q',
  'Ctrl+F4',
  'Alt+F4',
  'Ctrl+Tab',
  'Ctrl+Shift+Tab',
  'Ctrl+PageUp',
  'Ctrl+PageDown',
  ...digits,
  'Cmd+Alt+ArrowLeft',
  'Cmd+Alt+ArrowRight',
  'Mod+L',
  'Alt+D',
  'F6',
  'Mod+R',
  'Mod+Shift+R',
  'F5',
  'Ctrl+F5',
  'Mod+F',
  'Mod+G',
  'Mod+Shift+G',
  'F3',
  'Mod+P',
  'Mod+S',
  'Mod+O',
  'Mod+D',
  'Mod+Shift+D',
  'Mod+Shift+B',
  'Mod+Shift+O',
  'Mod+H',
  'Cmd+Y',
  'Mod+J',
  'Mod+Shift+Delete',
  'Mod+=',
  'Mod++',
  'Mod+-',
  'Mod+0',
  'Alt+ArrowLeft',
  'Alt+ArrowRight',
  'Cmd+[',
  'Cmd+]',
  'Backspace',
  'F11',
  'Mod+Shift+F',
  'Ctrl+Cmd+F',
  'F12',
  'Mod+Shift+I',
  'Mod+Shift+J',
  'Mod+Shift+C',
  'Mod+U',
  'Cmd+Alt+I',
  'Mod+Shift+M',
  'Mod+Shift+Q',
  'Mod+E',
  'Mod+K',
]

/** Exceptions to RESERVED_WEB that KuduCash binds anyway (spec notes to 7.4). */
export const RESERVED_EXCEPTIONS: readonly string[] = ['Mod+K', 'F6']

/**
 * Kept for later features' global commands (plan decision 14). `N` was kept here until
 * FEAT-REGISTER's `transaction.new` took it (M7b), and `/` until FEAT-SEARCH's `search.open`.
 */
export const RESERVED_FOR_LATER: readonly string[] = []

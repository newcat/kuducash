import type { LineTip } from './lineTypes'

/** Widths are estimates: an SVG has no text layout to ask before it is drawn. */
const CHAR = 7
const NOTE_CHAR = 6.5
const PAD = 12
const COLUMN_GAP = 24
const ICON_COLUMN = 24
const TITLE_BASELINE = 22
const ROW = 20
const NOTE_ROW = 16
/** Space between a row and a note about all the marked rows. */
const NOTE_GAP = 6
const NOTE_CHARS = 44

export interface TipRow {
  /** The name, or the whole line when it has no amount of its own. */
  text: string
  amount: string | null
  marker: boolean
  y: number
}
export interface TipLayout {
  w: number
  h: number
  titleY: number
  rows: readonly TipRow[]
  notes: readonly { text: string; y: number }[]
  /** Offsets from the box's left edge: text starts, amounts end, icons start. */
  textX: number
  amountX: number
  iconX: number
}

/** Breaks a text at spaces into lines of at most `max` characters; a longer word stays whole. */
export function wrapText(text: string, max: number): string[] {
  const lines: string[] = []
  // Only plain spaces: a no-break space holds an amount and its currency together.
  for (const word of text.split(' ')) {
    const last = lines[lines.length - 1]
    if (last !== undefined && last.length + 1 + word.length <= max) {
      lines[lines.length - 1] = `${last} ${word}`
    } else lines.push(word)
  }
  return lines
}

/**
 * Where a tooltip's parts go: names on the left, amounts in a column ending on the right, and the
 * warning icon after them. A note that all marked rows share is said once, below the rows;
 * otherwise each note sits under its own row.
 */
export function layoutTip(tip: LineTip): TipLayout {
  const distinct = new Set(tip.lines.filter((l) => l.marker).map((l) => l.note ?? ''))
  const shared = distinct.size === 1 ? ([...distinct][0] ?? '') : ''
  const rows: TipRow[] = []
  const notes: { text: string; y: number }[] = []
  let y = TITLE_BASELINE
  const addNote = (note: string) => {
    for (const text of wrapText(note, NOTE_CHARS)) {
      y += NOTE_ROW
      notes.push({ text, y })
    }
  }
  for (const l of tip.lines) {
    y += ROW
    rows.push({ text: l.name ?? l.text, amount: l.amount ?? null, marker: l.marker, y })
    if (shared === '' && l.note) addNote(l.note)
  }
  if (shared !== '') {
    y += NOTE_GAP
    addNote(shared)
  }

  const longest = (texts: readonly string[]) => Math.max(0, ...texts.map((s) => s.length))
  const pairs = rows.filter((r) => r.amount !== null)
  const pairWidth =
    pairs.length === 0
      ? 0
      : longest(pairs.map((r) => r.text)) * CHAR +
        COLUMN_GAP +
        longest(pairs.map((r) => r.amount ?? '')) * CHAR
  const wholeWidth = longest(rows.filter((r) => r.amount === null).map((r) => r.text)) * CHAR
  const icons = rows.some((r) => r.marker) ? ICON_COLUMN : 0
  const content = Math.max(
    tip.title.length * CHAR,
    Math.max(pairWidth, wholeWidth) + icons,
    longest(notes.map((n) => n.text)) * NOTE_CHAR,
  )
  const w = content + 2 * PAD
  return {
    w,
    h: y + PAD,
    titleY: TITLE_BASELINE,
    rows,
    notes,
    textX: PAD,
    amountX: w - PAD - icons,
    iconX: w - PAD - 16,
  }
}

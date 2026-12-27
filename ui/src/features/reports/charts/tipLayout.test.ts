// @vitest-environment node
import { describe, expect, it } from 'vitest'
import { layoutTip, wrapText } from './tipLayout'

const line = (name: string, amount: string, note?: string) => ({
  text: `${name}: ${amount}`,
  name,
  amount,
  marker: note !== undefined,
  ...(note === undefined ? {} : { note }),
})
const STALE = 'The price is from Jul 5, 2026.'

describe('layoutTip', () => {
  it('says a note that all marked rows share once, below the rows', () => {
    const l = layoutTip({
      title: 'Jul 2026',
      lines: [line('Own', '€3.00', STALE), line('Owe', '−€1.00'), line('Net', '€2.00', STALE)],
    })
    expect(l.notes.map((n) => n.text)).toEqual([STALE])
    expect(l.rows.map((r) => r.marker)).toEqual([true, false, true])
    expect(l.notes[0]?.y).toBeGreaterThan(l.rows[2]?.y ?? Infinity)
    expect(l.h).toBeGreaterThan(l.notes[0]?.y ?? Infinity)
  })

  it('puts different notes under their own rows', () => {
    const l = layoutTip({
      title: 'Jul 2026',
      lines: [line('Own', '€3.00', 'First.'), line('Net', '€2.00', 'Second.')],
    })
    const ys = [l.rows[0]?.y, l.notes[0]?.y, l.rows[1]?.y, l.notes[1]?.y]
    expect(ys).toEqual([...ys].sort((a, b) => (a ?? 0) - (b ?? 0)))
    expect(l.notes.map((n) => n.text)).toEqual(['First.', 'Second.'])
  })

  it('keeps room for the icon beside the amounts only when a row is marked', () => {
    const plain = layoutTip({ title: 'J', lines: [line('Own', '€3.00')] })
    const marked = layoutTip({ title: 'J', lines: [line('Own', '€3.00', 'N.')] })
    expect(plain.amountX).toBe(plain.w - 12)
    expect(marked.iconX).toBeGreaterThan(marked.amountX)
  })

  it('shows a line without an amount whole', () => {
    const l = layoutTip({ title: 'J', lines: [{ text: 'Saved €5.00', marker: false }] })
    expect(l.rows[0]).toMatchObject({ text: 'Saved €5.00', amount: null })
  })
})

describe('wrapText', () => {
  it('breaks at spaces, never at a no-break space', () => {
    expect(wrapText('left out: 10\u00a0VWCE, 5\u00a0ABC', 12)).toEqual([
      'left out:',
      '10\u00a0VWCE,',
      '5\u00a0ABC',
    ])
  })
  it('keeps an overlong word whole', () => {
    expect(wrapText('a verylongword b', 5)).toEqual(['a', 'verylongword', 'b'])
  })
})

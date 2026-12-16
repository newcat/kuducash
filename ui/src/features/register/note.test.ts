// @vitest-environment node
import { describe, expect, it } from 'vitest'
import { notePreview } from './note'

/** What a row shows of the transaction's note (FEAT-REGISTER 3.1). */
describe('notePreview', () => {
  it('FEAT-REGISTER-AC41: a one-line note shows whole', () => {
    expect(notePreview('Weekly shop')).toEqual({ first: 'Weekly shop', more: false })
  })

  it('FEAT-REGISTER-AC41: a note of several lines shows its first line, and says there is more', () => {
    expect(notePreview('Line one\nLine two')).toEqual({ first: 'Line one', more: true })
  })

  it('FEAT-REGISTER-AC41: a note starting with a blank line shows its first non-empty line', () => {
    expect(notePreview('\nsecond')).toEqual({ first: 'second', more: false })
    expect(notePreview('  first  \n\n')).toEqual({ first: 'first', more: false })
  })

  it('no note, or only blanks, shows nothing', () => {
    expect(notePreview(null)).toBeNull()
    expect(notePreview('  \n ')).toBeNull()
  })
})

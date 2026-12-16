// @vitest-environment node
import { describe, expect, it } from 'vitest'
import { afterOpen, sourceOf } from './flow'
import { anInfo, aSummary } from './testing'

describe('afterOpen', () => {
  it('FEAT-IMPORT-BANK-AC10: several statements lead to the picker', () => {
    const statements = [anInfo(), anInfo({ index: 1 })]
    expect(afterOpen('s', { kind: 'choose', statements })).toEqual({
      kind: 'pick',
      source: 's',
      statements,
    })
  })

  it('FEAT-IMPORT-BANK-AC11: a remembered account leads to the proposal', () => {
    expect(afterOpen('s', { kind: 'propose_account', account: 'a1' })).toEqual({
      kind: 'propose',
      source: 's',
      account: 'a1',
    })
  })

  it('FEAT-IMPORT-BANK-AC9: another currency keeps the source for a new account', () => {
    expect(afterOpen('s', { kind: 'wrong_currency', statement: 'USD', account: 'EUR' })).toEqual({
      kind: 'wrong_currency',
      source: 's',
      statement: 'USD',
      currency: 'EUR',
    })
  })

  it('a statement with lines to look at goes to the review', () => {
    const summary = aSummary()
    expect(afterOpen('s', { kind: 'review', summary, csv: null })).toEqual({
      kind: 'review',
      source: 's',
      summary,
      csv: null,
    })
  })

  it('a statement without lines, or with every line already imported, has nothing to review', () => {
    expect(
      afterOpen('s', { kind: 'review', summary: aSummary({ lines: 0, new: 0 }), csv: null }),
    ).toMatchObject({
      kind: 'empty',
      why: 'no_lines',
    })
    expect(
      afterOpen('s', {
        kind: 'review',
        summary: aSummary({ lines: 5, new: 0, matches: 0, already_imported: 5 }),
        csv: null,
      }),
    ).toMatchObject({ kind: 'empty', why: 'all_imported' })
  })

  it('only states with a file hold a source', () => {
    expect(sourceOf({ kind: 'choose', problem: null })).toBeNull()
    expect(sourceOf({ kind: 'error', code: 'x', message: 'm' })).toBeNull()
    expect(sourceOf({ kind: 'reading', source: 's' })).toBe('s')
  })
})

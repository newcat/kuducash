// @vitest-environment node
import { describe, expect, it } from 'vitest'
import { canLeave, initial, sourceOf, stepOf, transition, type FlowState } from './flow'
import { aCheck, aReport } from './testing'

const ready = aCheck()
const blocked = aCheck({ ready: false })

describe('the import flow (FEAT-IMPORT-GNUCASH 2)', () => {
  it('starts at step 1, or with the check of a dropped file', () => {
    expect(initial(null)).toEqual({ step: 'choose', problem: null })
    expect(initial('s1')).toEqual({ step: 'checking', source: 's1' })
    expect(stepOf(initial('s1')).n).toBe(1)
  })

  it('choose → checking → check → book → protection → importing → result', () => {
    let s: FlowState = initial(null)
    s = transition(s, { type: 'chosen', source: 's1' })
    expect(s).toEqual({ step: 'checking', source: 's1' })
    s = transition(s, { type: 'checked', check: ready })
    expect(stepOf(s)).toEqual({ n: 2, title: 'import.steps.check' })
    s = transition(s, { type: 'continue' })
    expect(stepOf(s).n).toBe(3)
    s = transition(s, { type: 'continue' })
    expect(s.step).toBe('protection')
    s = transition(s, { type: 'import' })
    expect(s.step).toBe('importing')
    expect(canLeave(s)).toBe(false)
    const done = {
      kind: 'done' as const,
      book: { book_id: 'b', name: 'Household', encrypted: false, format_version: 1 },
      file_name: 'Household.kuducash',
      recovery_key: null,
      report: aReport(),
    }
    s = transition(s, { type: 'imported', result: done })
    expect(s).toEqual({ step: 'result', done })
    expect(sourceOf(s)).toBeNull()
  })

  it('a blocked check has no Continue; Choose another file goes back to step 1', () => {
    const s: FlowState = { step: 'check', source: 's1', check: blocked }
    expect(transition(s, { type: 'continue' })).toBe(s)
    expect(transition(s, { type: 'choose_another' })).toEqual({ step: 'choose', problem: null })
  })

  it('a failed check returns to step 1 with its message', () => {
    const s = transition(initial('s1'), { type: 'check_failed', problem: 'Unreadable' })
    expect(s).toEqual({ step: 'choose', problem: 'Unreadable' })
  })

  it('Esc leaves from every step but the import itself, dropping the source', () => {
    const check: FlowState = { step: 'check', source: 's1', check: ready }
    const left = transition(check, { type: 'cancel' })
    expect(left).toEqual({ step: 'left' })
    expect(sourceOf(check)).toBe('s1')
    expect(sourceOf(left)).toBeNull()
    const importing: FlowState = { step: 'importing', source: 's1', check: ready }
    expect(transition(importing, { type: 'cancel' })).toBe(importing)
  })

  it('FEAT-IMPORT-GNUCASH-AC29: a blocked import result returns to step 2 with the new problems', () => {
    const importing: FlowState = { step: 'importing', source: 's1', check: ready }
    const s = transition(importing, {
      type: 'imported',
      result: { kind: 'blocked', check: blocked },
    })
    expect(s).toEqual({ step: 'check', source: 's1', check: blocked })
  })

  it('a mismatch ends in the failure view; a failed import goes back to protection', () => {
    const importing: FlowState = { step: 'importing', source: 's1', check: ready }
    const mismatch = {
      kind: 'mismatch' as const,
      accounts: [['Checking']],
      expected_transactions: 4,
      imported_transactions: 4,
    }
    expect(transition(importing, { type: 'imported', result: mismatch }).step).toBe('failure')
    expect(transition(importing, { type: 'import_failed' }).step).toBe('protection')
  })
})

import { describe, expect, it } from 'vitest'
import type { ShellState } from '@/stores/shell'
import { documentTitle, windowTitle } from './title'

const open: ShellState = {
  kind: 'open',
  book: { book_id: 'b', name: 'Household', encrypted: true, format_version: 1 },
}

describe('titles', () => {
  it('UX-APP-SHELL-AC19: desktop "Household — ocash", web "Checking · Household — ocash", unlock "ocash"', () => {
    expect(windowTitle(open)).toBe('Household — ocash')
    expect(documentTitle(open, 'Checking')).toBe('Checking · Household — ocash')
    expect(documentTitle(open, null)).toBe('Household — ocash')
    const unlock: ShellState = {
      kind: 'unlock',
      target: null,
      next: null,
      reason: null,
      remembered: false,
    }
    expect(windowTitle(unlock)).toBe('ocash')
    expect(documentTitle(unlock, 'Unlock')).toBe('ocash')
    expect(documentTitle({ kind: 'start' }, null)).toBe('ocash')
  })
})

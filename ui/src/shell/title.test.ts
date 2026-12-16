// @vitest-environment node
import { describe, expect, it } from 'vitest'
import type { ShellState } from '@/stores/shell'
import { documentTitle, windowTitle } from './title'

const open: ShellState = {
  kind: 'open',
  book: { book_id: 'b', name: 'Household', encrypted: true, format_version: 1 },
}

describe('titles', () => {
  it('UX-APP-SHELL-AC19: desktop "Household — KuduCash", web "Checking · Household — KuduCash", unlock "KuduCash"', () => {
    expect(windowTitle(open)).toBe('Household — KuduCash')
    expect(documentTitle(open, 'Checking')).toBe('Checking · Household — KuduCash')
    expect(documentTitle(open, null)).toBe('Household — KuduCash')
    const unlock: ShellState = {
      kind: 'unlock',
      target: null,
      next: null,
      reason: null,
      remembered: false,
    }
    expect(windowTitle(unlock)).toBe('KuduCash')
    expect(documentTitle(unlock, 'Unlock')).toBe('KuduCash')
    expect(documentTitle({ kind: 'start' }, null)).toBe('KuduCash')
  })
})

// @vitest-environment node
import { describe, expect, it } from 'vitest'
import { insertSpaces, nextTab } from './textarea'

describe('insertSpaces', () => {
  it('FEAT-PRICE-PROVIDERS-AC21: inserts two spaces at the caret', () => {
    expect(insertSpaces('a', 1, 1)).toEqual({ value: 'a  ', caret: 3 })
    expect(insertSpaces('ab', 1, 1)).toEqual({ value: 'a  b', caret: 3 })
  })
  it('replaces a selection, in either direction', () => {
    expect(insertSpaces('hello world', 0, 5)).toEqual({ value: '   world', caret: 2 })
    expect(insertSpaces('hello world', 5, 0)).toEqual({ value: '   world', caret: 2 })
  })
})

describe('nextTab', () => {
  it('Tab inserts spaces', () => {
    expect(nextTab('typing', 'Tab')).toEqual({ state: 'typing', action: 'insert' })
  })
  it('FEAT-PRICE-PROVIDERS-AC21: Escape then Tab leaves the field', () => {
    const esc = nextTab('typing', 'Escape')
    expect(esc).toEqual({ state: 'escaped', action: 'none' })
    expect(nextTab(esc.state, 'Tab')).toEqual({ state: 'typing', action: 'leave' })
  })
  it('another key ends the Escape', () => {
    expect(nextTab('escaped', 'a')).toEqual({ state: 'typing', action: 'none' })
    expect(nextTab('typing', 'Tab').action).toBe('insert')
  })
  it('Shift+Tab always leaves', () => {
    expect(nextTab('typing', 'Tab', true).action).toBe('leave')
  })
})

// @vitest-environment node
import { describe, expect, it } from 'vitest'
import { nextTypeaheadMatch } from './typeahead'

const labels = ['January', 'February', 'March', 'April', 'May', 'June']

describe('nextTypeaheadMatch', () => {
  it('one letter finds the next option after the current one that starts with it', () => {
    expect(nextTypeaheadMatch(labels, 0, 'm')).toBe(2)
    expect(nextTypeaheadMatch(labels, 2, 'm')).toBe(4)
  })

  it('wraps around past the last option', () => {
    expect(nextTypeaheadMatch(labels, 4, 'm')).toBe(2)
    expect(nextTypeaheadMatch(labels, 5, 'f')).toBe(1)
  })

  it('a repeated letter cycles like the single letter', () => {
    expect(nextTypeaheadMatch(labels, 2, 'mm')).toBe(4)
  })

  it('several letters keep the current option while it still matches', () => {
    expect(nextTypeaheadMatch(labels, 2, 'ma')).toBeUndefined()
    expect(nextTypeaheadMatch(labels, 2, 'may')).toBe(4)
  })

  it('ignores case and finds nothing without a match', () => {
    expect(nextTypeaheadMatch(labels, 0, 'J')).toBe(5)
    expect(nextTypeaheadMatch(labels, 0, 'x')).toBeUndefined()
  })

  it('works without a current option', () => {
    expect(nextTypeaheadMatch(labels, -1, 'a')).toBe(3)
  })

  it('the only match being the current option is no match', () => {
    expect(nextTypeaheadMatch(labels, 3, 'a')).toBeUndefined()
  })
})

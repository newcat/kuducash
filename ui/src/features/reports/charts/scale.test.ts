// @vitest-environment node
import { describe, expect, it } from 'vitest'
import { linearScale } from './scale'

describe('linearScale', () => {
  it('keeps zero in the domain for all-positive data', () => {
    const s = linearScale(['1200.00', '8420.10'], 200)
    expect(s.ticks[0]).toBe('0')
    expect(s.y('0')).toBe(200)
  })

  it('keeps zero in the domain for all-negative data', () => {
    const s = linearScale(['-500.00', '-120.50'], 100)
    expect(s.ticks[s.ticks.length - 1]).toBe('0')
    expect(s.y('0')).toBe(0)
    expect(s.y(s.ticks[0] as string)).toBe(100)
  })

  it('has nice ticks for 0 to 8420.10', () => {
    const s = linearScale(['0.00', '8420.10'], 200)
    expect(s.ticks).toEqual(['0', '2000', '4000', '6000', '8000', '10000'])
    expect(s.y('0')).toBe(200)
    expect(s.y('10000')).toBe(0)
    expect(s.y('5000')).toBe(100)
  })

  it('uses 2.5 steps and negative ticks when the data crosses zero', () => {
    const s = linearScale(['-100', '1000'], 100)
    expect(s.ticks).toContain('0')
    expect(s.ticks[0]).toBe('-250')
  })

  it('copes with no data and with all zeros', () => {
    expect(linearScale([], 100).ticks).toEqual(['0', '0.2', '0.4', '0.6', '0.8', '1'])
    const s = linearScale(['0', '0.00'], 100)
    expect(s.y('0')).toBe(100)
  })
})

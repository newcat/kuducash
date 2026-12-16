// @vitest-environment node
import { describe, expect, it } from 'vitest'
import currencies from '@/api/generated/currencies.json'
import { defaultCurrency, REGION_CURRENCY } from './region-currency'

describe('region currency', () => {
  it('FEAT-BOOK-CREATE-AC1: defaultCurrency: de-DE EUR, en-US USD, en-GB GBP, xx fallback EUR', () => {
    expect(defaultCurrency('de-DE')).toBe('EUR')
    expect(defaultCurrency('en-US')).toBe('USD')
    expect(defaultCurrency('en-GB')).toBe('GBP')
    expect(defaultCurrency('de-CH')).toBe('CHF')
    // A language alone takes its likely region.
    expect(defaultCurrency('ja')).toBe('JPY')
    expect(defaultCurrency('xx')).toBe('EUR')
    expect(defaultCurrency('not a locale')).toBe('EUR')
  })

  it('REGION_CURRENCY values are all ISO currencies of the core', () => {
    const known = new Set(currencies.map((c) => c.code))
    const unknown = Object.entries(REGION_CURRENCY).filter(([, code]) => !known.has(code))
    expect(unknown).toEqual([])
    expect(Object.keys(REGION_CURRENCY).length).toBeGreaterThan(240)
  })
})

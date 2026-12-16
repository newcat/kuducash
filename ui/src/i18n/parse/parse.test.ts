// @vitest-environment node
import { describe, expect, it } from 'vitest'
import type { CommodityView } from '../format/commodity'
import { parseAmount } from './amount'
import { expandYear, parseDateText } from './date'
import { separatorsFor } from './separators'

const eur = { kind: 'currency', code: 'EUR', scale: 2 } as const
const jpy: CommodityView = { kind: 'currency', code: 'JPY', scale: 0 }
const value = (r: ReturnType<typeof parseAmount>) => (r.ok ? r.value : r.error)

describe('amount parsing', () => {
  it('NFR-I18N-AC3: de-DE parsing', () => {
    const p = (s: string) => value(parseAmount(s, 'de-DE', eur))
    expect(['1234,5', '1.234,5', '12.5', '1.234', '+12,50 €', '−7,00'].map(p)).toEqual([
      '1234.50',
      '1234.50',
      '12.50',
      '1234.00',
      '12.50',
      '-7.00',
    ])
  })

  it('NFR-I18N-AC4: en-US, hi-IN, de-CH parsing', () => {
    const p = (s: string, l: string) => value(parseAmount(s, l, eur))
    expect(p('1,234.5', 'en-US')).toBe('1234.50')
    expect(p('12,5', 'en-US')).toBe('12.50')
    expect(p('1,234', 'en-US')).toBe('1234.00')
    expect(p('€1,234.50', 'en-US')).toBe('1234.50')
    expect(p('EUR 1,234.50', 'en-US')).toBe('1234.50')
    expect(p('12,34,567.89', 'hi-IN')).toBe('1234567.89')
    expect(p('1’234.50', 'de-CH')).toBe('1234.50')
    expect(p("1'234.50", 'de-CH')).toBe('1234.50')
  })

  it('NFR-I18N-AC5: invalid de-DE input is rejected', () => {
    for (const s of ['12.34,5', '12,345', '1,2,3', '(5,00)', '5-', '', 'abc', '1-2-', '5 $']) {
      expect(parseAmount(s, 'de-DE', eur).ok, s).toBe(false)
    }
    expect(parseAmount('12,345', 'de-DE', eur)).toEqual({ ok: false, error: 'too_many_decimals' })
    expect(parseAmount('12,5', 'de-DE', jpy)).toEqual({ ok: false, error: 'too_many_decimals' })
  })

  it('NFR-I18N-AC6: arithmetic', () => {
    expect(parseAmount('100/3', 'en-US', eur)).toEqual({
      ok: true,
      value: '33.33',
      rounded: true,
      expression: true,
    })
    expect(parseAmount('12,50+3,20', 'de-DE', eur)).toEqual({
      ok: true,
      value: '15.70',
      rounded: false,
      expression: true,
    })
    expect(parseAmount('5/0', 'en-US', eur)).toEqual({ ok: false, error: 'division_by_zero' })
    expect(value(parseAmount('(2+3)*-2', 'en-US', eur))).toBe('-10.00')
    expect(value(parseAmount('0.125*1', 'en-US', eur))).toBe('0.12')
    expect(value(parseAmount('2*', 'en-US', eur))).toBe('invalid')
    expect(value(parseAmount('9999999999999999999999999999*10', 'en-US', eur))).toBe('too_large')
  })

  it('NFR-I18N 4.3: a value copied in the other convention is read in that convention', () => {
    expect(parseAmount('1,234.50', 'de-DE', eur)).toEqual({
      ok: true,
      value: '1234.50',
      rounded: false,
      expression: false,
    })
    expect(parseAmount('1 234,50 €', 'fr-FR', eur)).toMatchObject({
      ok: true,
      value: '1234.50',
    })
    expect(value(parseAmount('1 234,50 €', 'fr-FR', eur))).toBe('1234.50')
  })

  it('native digits are normalised', () => {
    expect(value(parseAmount('١٢٣', 'ar-EG', jpy))).toBe('123')
  })

  it('separators come from CLDR, with both de-CH apostrophes', () => {
    expect(separatorsFor('de-DE')).toMatchObject({ decimal: ',', group: '.', primary: 3 })
    expect(separatorsFor('hi-IN')).toMatchObject({ primary: 3, secondary: 2 })
    expect(separatorsFor('de-CH').groupAlt).toEqual(expect.arrayContaining(["'", '’']))
  })
})

describe('date parsing', () => {
  it('NFR-I18N-AC9: two-digit years and impossible dates', () => {
    expect(expandYear(47, 2026)).toBe(1947)
    expect(expandYear(46, 2026)).toBe(2046)
    expect(expandYear(26, 2026)).toBe(2026)
    expect(parseDateText('31.02.2026', 'de-DE', false, 2026).ok).toBe(false)
    expect(parseDateText('2026-11-28', 'de-DE', false, 2026)).toEqual({
      ok: true,
      value: '2026-11-28',
    })
    expect(parseDateText('28.11.26', 'de-DE', false, 2026)).toEqual({
      ok: true,
      value: '2026-11-28',
    })
    expect(parseDateText('11/28/2026', 'en-US', false, 2026)).toEqual({
      ok: true,
      value: '2026-11-28',
    })
    expect(parseDateText('1899-12-31', 'en-US', true, 2026)).toEqual({
      ok: false,
      error: 'out_of_range',
    })
    expect(parseDateText('29.02.2028', 'de-DE', false, 2026).ok).toBe(true)
    expect(parseDateText('hello', 'de-DE', false, 2026)).toEqual({ ok: false, error: 'invalid' })
  })
})

// @vitest-environment node
import { describe, expect, it } from 'vitest'
import type { CommodityView } from '../format/commodity'
import { parsePrice } from './price'

const EUR: CommodityView = { kind: 'currency', code: 'EUR', scale: 2 }

describe('parsePrice', () => {
  it('FEAT-PRICES-AC4: zero and negative prices are not positive; unparsable text is invalid', () => {
    for (const text of ['0', '-5', '0.00'])
      expect(parsePrice(text, 'en-US', EUR), text).toEqual({ ok: false, error: 'not_positive' })
    expect(parsePrice('abc', 'en-US', EUR)).toEqual({ ok: false, error: 'invalid' })
  })

  it('UX-DESIGN-SYSTEM-AC19: is not bound to the currency scale and keeps the decimals typed', () => {
    const ok = (value: string) => ({ ok: true, value, rounded: false, expression: false })
    expect(parsePrice('98,41', 'de-DE', EUR)).toEqual(ok('98.41'))
    expect(parsePrice('1.234,5', 'de-DE', EUR)).toEqual(ok('1234.5'))
    expect(parsePrice('105', 'en-US', EUR)).toEqual(ok('105'))
    expect(parsePrice('0.9234', 'en-US', EUR)).toEqual(ok('0.9234'))
    expect(parsePrice('98.50', 'en-US', EUR)).toEqual(ok('98.50'))
    expect(parsePrice('100,00', 'de-DE', EUR)).toEqual(ok('100.00'))
    expect(parsePrice('98.41 EUR', 'en-US', EUR)).toEqual(ok('98.41'))
  })

  it('works out expressions without padding', () => {
    expect(parsePrice('1/4', 'en-US', EUR)).toEqual({
      ok: true,
      value: '0.25',
      rounded: false,
      expression: true,
    })
  })
})

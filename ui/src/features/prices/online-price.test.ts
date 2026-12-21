// @vitest-environment node
import { describe, expect, it } from 'vitest'
import type { PriceLookupDto } from '@/api/generated/types'
import { lookupSummary, paramErrors, paramsValid, submitParams } from './online-price'

const none: PriceLookupDto = {
  provider: null,
  provider_name: null,
  provider_deleted: false,
  isin: null,
  params: [],
  any_providers: true,
}

describe('lookupSummary', () => {
  it('no provider', () => {
    expect(lookupSummary(none)).toEqual({ provider: { kind: 'none' }, isin: null, params: [] })
  })
  it('a named provider, its ISIN and parameters as "key: value" lines', () => {
    expect(
      lookupSummary({
        ...none,
        provider: 'pp-bank',
        provider_name: 'My bank',
        isin: 'IE00BK5BQT80',
        params: [{ key: 'fund_id', value: '12345' }],
      }),
    ).toEqual({
      provider: { kind: 'named', name: 'My bank' },
      isin: 'IE00BK5BQT80',
      params: ['fund_id: 12345'],
    })
  })
  it('FEAT-PRICE-PROVIDERS-AC5: a deleted provider is said so, and keeps its other settings', () => {
    expect(
      lookupSummary({ ...none, provider_deleted: true, isin: 'IE00BK5BQT80' }).provider,
    ).toEqual({ kind: 'deleted' })
  })
})

describe('paramErrors and paramsValid', () => {
  it('accepts well-formed rows and ignores blank ones', () => {
    const rows = [
      { key: 'fund_id', value: '12345' },
      { key: '', value: '' },
    ]
    expect(paramsValid(rows)).toBe(true)
    expect(paramsValid([])).toBe(true)
  })
  it('names the row with a bad key or value', () => {
    const e = paramErrors([
      { key: 'Fund', value: '1' },
      { key: 'ok', value: '' },
      { key: '', value: 'x' },
      { key: 'multi', value: 'a\nb' },
      { key: 'long', value: 'x'.repeat(257) },
    ])
    expect(e.get(0)).toBe('error.price_lookup.invalid_param_key')
    expect(e.get(1)).toBe('error.price_lookup.invalid_param_value')
    expect(e.get(2)).toBe('error.price_lookup.invalid_param_key')
    expect(e.get(3)).toBe('error.price_lookup.invalid_param_value')
    expect(e.get(4)).toBe('error.price_lookup.invalid_param_value')
  })
  it('a repeated key is an error on the later row', () => {
    const e = paramErrors([
      { key: 'a', value: '1' },
      { key: 'a', value: '2' },
    ])
    expect([...e]).toEqual([[1, 'error.price_lookup.duplicate_param_key']])
  })
  it('a key of 33 characters is too long, 32 is fine', () => {
    expect(paramsValid([{ key: 'k'.repeat(32), value: '1' }])).toBe(true)
    expect(paramsValid([{ key: 'k'.repeat(33), value: '1' }])).toBe(false)
  })
  it('more than 20 parameters are too many', () => {
    const rows = Array.from({ length: 21 }, (_, i) => ({ key: `k${String(i)}`, value: '1' }))
    expect(paramsValid(rows)).toBe(false)
    expect(paramsValid(rows.slice(0, 20))).toBe(true)
  })
})

describe('submitParams', () => {
  it('drops blank rows and remembers where each kept row was', () => {
    expect(
      submitParams([
        { key: '', value: '' },
        { key: 'a', value: '1' },
        { key: ' ', value: '' },
        { key: 'b', value: '2' },
      ]),
    ).toEqual({
      params: [
        { key: 'a', value: '1' },
        { key: 'b', value: '2' },
      ],
      rowOf: [1, 3],
    })
  })
})

// @vitest-environment node
import { describe, expect, it } from 'vitest'
import { createKuduCashI18n } from '@/i18n'
import type { PriceOutcomeDto } from '@/api/generated/types'
import {
  kindName,
  outcomeMessage,
  requestLine,
  warningMessage,
  type OutcomeTranslate,
} from './outcome'

const i18n = createKuduCashI18n('en')
const t: OutcomeTranslate = (key, params) => i18n.global.t(key, params)
const months: Record<string, string> = { '10': 'Oct', '12': 'Dec' }
const formatDate = (d: string) => {
  const [y, m, day] = d.split('-')
  return `${(day ?? '').replace(/^0/, '')} ${months[m ?? ''] ?? ''} ${y ?? ''}`
}
const ctx = { symbol: 'VWCE', formatDate, formatPrice: (v: string) => v }
const msgOf = (o: PriceOutcomeDto) => outcomeMessage(o, t, ctx)

describe('outcomeMessage', () => {
  it('DOM-PRICE-PROVIDER-AC6: a wrong result is said in words, never in codes', () => {
    const reasons = {
      not_decimal: 'price',
      number_not_decimal: 'price',
      not_positive: 'price',
      too_many_digits: 'price',
      unknown_currency: 'currency',
      same_as_commodity: 'currency',
      invalid_date: 'date',
      after_request: 'date',
    }
    const texts = Object.entries(reasons).map(
      ([reason, field]) => msgOf({ kind: 'invalid_result', field, reason }).text,
    )
    expect(new Set(texts).size).toBe(texts.length)
    for (const text of texts) expect(text).not.toMatch(/_|price_providers/)
    expect(
      msgOf({ kind: 'invalid_result', field: 'currency', reason: 'same_as_commodity' }).text,
    ).toBe(
      "The provider returned VWCE as the price's currency. A price has to be in another currency.",
    )
  })
  it('fetched says what one unit costs', () => {
    expect(
      msgOf({ kind: 'fetched', price: '98.412', currency: 'EUR', date: '2026-12-21', warnings: [] })
        .text,
    ).toBe('1 VWCE = 98.412 EUR on 21 Dec 2026')
  })
  it('a script error names its line', () => {
    expect(msgOf({ kind: 'script_error', message: 'The bank answered 401', line: 7 })).toEqual({
      text: 'Line 7: The bank answered 401',
      line: 7,
    })
  })
  it('a script error without a line is its message alone', () => {
    expect(msgOf({ kind: 'script_error', message: 'Oops', line: null })).toEqual({ text: 'Oops' })
  })
  it('every other kind has plain words and no line', () => {
    const all: PriceOutcomeDto[] = [
      { kind: 'no_provider' },
      { kind: 'needs_approval' },
      { kind: 'invalid_request', date: '2026-12-23' },
      { kind: 'invalid_result', field: 'price', reason: 'must be above zero' },
      { kind: 'network_error', host: 'api.mybank.example', reason: 'connection refused' },
      { kind: 'timed_out' },
      { kind: 'limit_exceeded', limit: 'memory' },
      { kind: 'limit_exceeded', limit: 'requests' },
      { kind: 'limit_exceeded', limit: 'response_size' },
    ]
    const texts = all.map((o) => msgOf(o).text)
    expect(new Set(texts).size).toBe(all.length)
    for (const [i, text] of texts.entries()) {
      expect(text, JSON.stringify(all[i])).not.toMatch(/^price_providers|Luau|sandbox|\bVM\b/i)
      expect(msgOf(all[i] as PriceOutcomeDto).line).toBeUndefined()
    }
    expect(texts[2]).toContain('23 Dec 2026')
    expect(texts[3]).toContain('price')
    expect(texts[4]).toContain('api.mybank.example')
  })
})

describe('warningMessage', () => {
  it('price_is_old names the date', () => {
    expect(warningMessage({ kind: 'price_is_old', date: '2026-12-10' }, t, formatDate)).toBe(
      'This price is from 10 Dec 2026.',
    )
  })
})

describe('requestLine', () => {
  const r = {
    method: 'GET',
    host: 'api.mybank.example',
    path: '/funds/12345',
    status: 200,
    millis: 400,
  }
  it('shows method, host, path, status and seconds', () => {
    expect(requestLine(r, t, 'en-US')).toBe('GET api.mybank.example/funds/12345 → 200, 0.4 s')
  })
  it('says so when nothing answered', () => {
    expect(requestLine({ ...r, status: null, millis: 10000 }, t, 'en-US')).toBe(
      'GET api.mybank.example/funds/12345 → no answer, 10.0 s',
    )
  })
})

describe('kindName', () => {
  it('spells the kind as the core does', () => {
    expect(kindName('script_error')).toBe('ScriptError')
    expect(kindName('timed_out')).toBe('TimedOut')
    expect(kindName('fetched')).toBe('Fetched')
  })
})

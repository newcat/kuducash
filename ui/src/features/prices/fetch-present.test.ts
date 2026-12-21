// @vitest-environment node
import { describe, expect, it } from 'vitest'
import type { PriceOutcomeDto } from '@/api/generated/types'
import { opensProvider, showsRateHint } from './fetch-present'

const usd: PriceOutcomeDto = {
  kind: 'fetched',
  price: '105.20',
  currency: 'USD',
  date: '2026-12-21',
  warnings: [],
}

describe('showsRateHint', () => {
  it('FEAT-PRICE-PROVIDERS-AC9: another currency and no Last price', () => {
    expect(showsRateHint(usd, 'EUR', null)).toBe(true)
  })
  it('another currency and a stale Last price', () => {
    expect(showsRateHint(usd, 'EUR', { stale: true })).toBe(true)
  })
  it('another currency with a fresh Last price (a rate exists): no hint', () => {
    expect(showsRateHint(usd, 'EUR', { stale: false })).toBe(false)
  })
  it('the row currency: no hint', () => {
    expect(showsRateHint({ ...usd, currency: 'EUR' }, 'EUR', null)).toBe(false)
  })
  it('a failure: no hint', () => {
    expect(showsRateHint({ kind: 'timed_out' }, 'EUR', null)).toBe(false)
  })
})

describe('opensProvider', () => {
  it('offers the provider on failures and approval, not on success or a deleted provider', () => {
    expect(opensProvider({ kind: 'done', outcome: { kind: 'needs_approval' } })).toBe(true)
    expect(opensProvider({ kind: 'done', outcome: { kind: 'timed_out' } })).toBe(true)
    expect(opensProvider({ kind: 'failed', code: 'client.network' })).toBe(true)
    expect(opensProvider({ kind: 'done', outcome: usd })).toBe(false)
    expect(opensProvider({ kind: 'done', outcome: { kind: 'no_provider' } })).toBe(false)
    expect(opensProvider({ kind: 'running', runId: 'r' })).toBe(false)
  })
})

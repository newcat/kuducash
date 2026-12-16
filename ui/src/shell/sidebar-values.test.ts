// @vitest-environment node
import { describe, expect, it } from 'vitest'
import type { SidebarValueDto } from '@/api/generated/types'
import { presentValue } from './sidebar-values'

const EUR = 'c-eur'
const USD = 'c-usd'
const VWCE = 'c-vwce'
const money = (amount: string, commodity = EUR) => ({ amount, commodity })

describe('presentValue', () => {
  it('FEAT-ACCOUNTS-AC8: a balance is shown as given, without a marker', () => {
    const v: SidebarValueDto = { kind: 'balance', money: money('3180.25') }
    expect(presentValue(v)).toEqual({
      amount: money('3180.25'),
      marker: null,
      holding: null,
      unconverted: [],
    })
  })

  it('FEAT-ACCOUNTS-AC10: holding tooltip parts, stale marker, missing shows no amount', () => {
    const holding = {
      quantity: money('5.0000', VWCE),
      unit_price: money('200', EUR),
      price_date: '2026-11-28',
    }
    const fresh = presentValue({
      kind: 'valued',
      valuation: { status: 'converted', amount: money('1000.00'), prices_used: [] },
      holding,
    })
    expect(fresh?.amount).toEqual(money('1000.00'))
    expect(fresh?.marker).toBeNull()
    expect(fresh?.holding).toEqual({
      quantity: money('5.0000', VWCE),
      unitPrice: money('200', EUR),
      date: '2026-11-28',
    })
    const stale = presentValue({
      kind: 'valued',
      valuation: { status: 'stale', amount: money('1000.00'), prices_used: [] },
      holding,
    })
    expect(stale?.marker).toBe('stale')
    const missing = presentValue({
      kind: 'valued',
      valuation: { status: 'missing', amount: null, prices_used: [] },
      holding: { quantity: money('5.0000', VWCE), unit_price: null, price_date: null },
    })
    expect(missing?.amount).toBeNull()
    expect(missing?.marker).toBe('missing')
  })

  it('FEAT-ACCOUNTS-AC11: incomplete aggregate keeps the known total and lists unconverted', () => {
    const v = presentValue({
      kind: 'aggregate',
      aggregate: {
        status: 'missing',
        known: money('2867.85'),
        unconverted: [money('1000.00', USD)],
        prices_used: [],
      },
    })
    expect(v?.amount).toEqual(money('2867.85'))
    expect(v?.marker).toBe('incomplete')
    expect(v?.unconverted).toEqual([money('1000.00', USD)])
    const complete = presentValue({
      kind: 'aggregate',
      aggregate: { status: 'converted', known: money('3787.85'), unconverted: [], prices_used: [] },
    })
    expect(complete?.marker).toBeNull()
  })

  it('category totals switched off show nothing', () => {
    expect(presentValue({ kind: 'not_shown' })).toBeNull()
  })
})

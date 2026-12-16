// @vitest-environment node
import { describe, expect, it } from 'vitest'
import { periodRange } from './period'

const JAN = { month: 1, day: 1 }

describe('periodRange', () => {
  it('this month, last month, this year, last year from 2026-12-07', () => {
    expect(periodRange('all', '2026-12-07', JAN)).toEqual({ from: null, to: null })
    expect(periodRange('this_month', '2026-12-07', JAN)).toEqual({
      from: '2026-12-01',
      to: '2026-12-31',
    })
    expect(periodRange('last_month', '2026-12-07', JAN)).toEqual({
      from: '2026-11-01',
      to: '2026-11-30',
    })
    expect(periodRange('this_year', '2026-12-07', JAN)).toEqual({
      from: '2026-01-01',
      to: '2026-12-31',
    })
    expect(periodRange('last_year', '2026-12-07', JAN)).toEqual({
      from: '2025-01-01',
      to: '2025-12-31',
    })
  })

  it('fiscal years use the book start: 04-01 → 2026-04-01..2027-03-31', () => {
    const april = { month: 4, day: 1 }
    expect(periodRange('this_fiscal_year', '2026-12-07', april)).toEqual({
      from: '2026-04-01',
      to: '2027-03-31',
    })
    expect(periodRange('last_fiscal_year', '2026-12-07', april)).toEqual({
      from: '2025-04-01',
      to: '2026-03-31',
    })
    expect(periodRange('this_fiscal_year', '2026-02-10', april)).toEqual({
      from: '2025-04-01',
      to: '2026-03-31',
    })
    expect(periodRange('this_fiscal_year', '2026-12-07', JAN)).toEqual({
      from: '2026-01-01',
      to: '2026-12-31',
    })
  })

  it('last month in January is December of the previous year', () => {
    expect(periodRange('last_month', '2026-01-15', JAN)).toEqual({
      from: '2025-12-01',
      to: '2025-12-31',
    })
    expect(periodRange('this_month', '2028-02-29', JAN)).toEqual({
      from: '2028-02-01',
      to: '2028-02-29',
    })
  })

  it('custom passes its dates through', () => {
    expect(periodRange('custom', '2026-12-07', JAN, { from: '2026-03-01', to: null })).toEqual({
      from: '2026-03-01',
      to: null,
    })
    expect(periodRange('custom', '2026-12-07', JAN)).toEqual({ from: null, to: null })
  })
})

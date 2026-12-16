// @vitest-environment node
import { describe, expect, it } from 'vitest'
import { historyQueryOf, parseHistoryQuery, periodOf, presetDates, toFilterDto } from './filters'

describe('history filters', () => {
  it('FEAT-HISTORY-AC5: the period and type survive a round trip through the URL', () => {
    const q = { from: '2026-12-03', to: '2026-12-09', type: 'accounts' }
    expect(historyQueryOf(parseHistoryQuery(q))).toEqual(q)
    const withAccount = { account: 'a-1', reconciled_since: '42' }
    expect(historyQueryOf(parseHistoryQuery(withAccount))).toEqual(withAccount)
  })

  it("presets match today's dates", () => {
    expect(presetDates('today', '2026-12-09')).toEqual({ from: '2026-12-09', to: '2026-12-09' })
    expect(presetDates('last7', '2026-12-09')).toEqual({ from: '2026-12-03', to: '2026-12-09' })
    expect(presetDates('last30', '2026-12-09')).toEqual({ from: '2026-11-10', to: '2026-12-09' })
    expect(presetDates('all', '2026-12-09')).toBeNull()
    expect(periodOf({ from: '2026-12-03', to: '2026-12-09' }, '2026-12-09')).toBe('last7')
    expect(periodOf({}, '2026-12-09')).toBe('all')
    // A reload on another day shows the same dates as Custom.
    expect(periodOf({ from: '2026-12-03', to: '2026-12-09' }, '2026-12-10')).toBe('custom')
  })

  it('a bad parameter is dropped', () => {
    expect(
      parseHistoryQuery({
        type: 'foo',
        reconciled_since: 'abc',
        from: '2026-02-30',
        to: ['2026-12-01', '2026-12-02'],
      }),
    ).toEqual({})
  })

  it('Today in Pacific/Auckland at 00:30 starts at local midnight', () => {
    // 00:30 on 2026-12-09 in Auckland (UTC+13) is 11:30 UTC the day before.
    const dto = toFilterDto({ from: '2026-12-09', to: '2026-12-09' }, 'Pacific/Auckland')
    expect(dto.from).toBe('2026-12-08T11:00:00Z')
    expect(dto.to).toBe('2026-12-09T11:00:00Z')
  })

  it('the account and reconcile point pass through; no dates means no bounds', () => {
    expect(toFilterDto({ type: 'book', account: 'a-1', reconciledSince: 7 }, 'UTC')).toEqual({
      from: null,
      to: null,
      origin: null,
      command: null,
      entity_type: 'book',
      account: 'a-1',
      reconciled_since: 7,
    })
  })
})

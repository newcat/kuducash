// @vitest-environment node
import { describe, expect, it } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import {
  DEFAULT_SEARCH_URL,
  filtersSet,
  nextSort,
  parseSearchUrl,
  searchQuery,
  type SearchUrl,
} from './url'
import { useSearchSession } from './session'

const url = (o: Partial<SearchUrl>): SearchUrl => ({ ...DEFAULT_SEARCH_URL, ...o })

describe('search route', () => {
  it('FEAT-SEARCH-AC12: the route holds the period but not the text', () => {
    const q = searchQuery(url({ period: 'this_year', close: true }))
    expect(q).toEqual({ period: 'this_year', close: '1' })
    expect(Object.keys(q)).not.toContain('text')
    expect(Object.keys(q)).not.toContain('amount_from')
  })

  it('FEAT-SEARCH-AC12: a fresh session has empty text and no amounts; the period comes from the route', () => {
    setActivePinia(createPinia())
    const session = useSearchSession()
    expect(session.text).toBe('')
    expect(session.amountFrom).toBeNull()
    expect(session.amountTo).toBeNull()
    expect(parseSearchUrl({ period: 'this_year' }).period).toBe('this_year')
  })

  it('FEAT-SEARCH-AC22: Close matches is close=1 and round-trips', () => {
    const u = url({ close: true, account: 'groceries', sub: false, status: 'cleared' })
    expect(searchQuery(u)).toEqual({
      account: 'groceries',
      sub: '0',
      status: 'cleared',
      close: '1',
    })
    expect(parseSearchUrl(searchQuery(u))).toEqual(u)
  })

  it('writes defaults as nothing, and sort with its direction', () => {
    expect(searchQuery(DEFAULT_SEARCH_URL)).toEqual({})
    expect(searchQuery(url({ sort: 'amount', dir: 'desc' }))).toEqual({
      sort: 'amount',
      dir: 'desc',
    })
    expect(searchQuery(url({ sort: 'date', dir: 'asc' }))).toEqual({ sort: 'date', dir: 'asc' })
  })

  it('keeps the dates of a custom period only', () => {
    expect(searchQuery(url({ period: 'custom', from: '2026-01-01', to: '2026-03-31' }))).toEqual({
      period: 'custom',
      from: '2026-01-01',
      to: '2026-03-31',
    })
    expect(parseSearchUrl({ period: 'this_year', from: '2026-01-01' }).from).toBeNull()
  })

  it('reads unknown or malformed values as defaults; a status needs an account', () => {
    const u = parseSearchUrl({
      period: 'someday',
      sort: 'size',
      dir: 'up',
      status: 'cleared',
      sub: '1',
      close: 'yes',
    })
    expect(u).toEqual(DEFAULT_SEARCH_URL)
    expect(parseSearchUrl({ account: 'a', status: 'cleared' }).status).toBe('cleared')
  })

  it('FEAT-SEARCH-AC10: activating a header sorts it, and repeating reverses', () => {
    let u = nextSort(DEFAULT_SEARCH_URL, 'amount')
    expect([u.sort, u.dir]).toEqual(['amount', 'asc'])
    u = nextSort(u, 'amount')
    expect([u.sort, u.dir]).toEqual(['amount', 'desc'])
    u = nextSort(u, 'date')
    expect([u.sort, u.dir]).toEqual(['date', 'desc'])
    u = nextSort(u, 'date')
    expect(u.dir).toBe('asc')
  })

  it('FEAT-SEARCH 3.6: filters are what Clear filters resets', () => {
    expect(filtersSet(DEFAULT_SEARCH_URL, false)).toBe(false)
    expect(filtersSet(url({ close: true, sort: 'amount' }), false)).toBe(false)
    expect(filtersSet(url({ period: 'last_year' }), false)).toBe(true)
    expect(filtersSet(DEFAULT_SEARCH_URL, true)).toBe(true)
    expect(filtersSet(url({ account: 'x' }), false)).toBe(true)
  })
})

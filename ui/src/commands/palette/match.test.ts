// @vitest-environment node
import { describe, expect, it } from 'vitest'
import { normalise, rank, score } from './match'

describe('palette matching', () => {
  it('UX-APP-SHELL-AC10: "ccard" ranks Credit card first', () => {
    expect(
      rank('ccard', [
        { id: 'a', label: 'Cash' },
        { id: 'b', label: 'Credit card' },
      ])[0]?.id,
    ).toBe('b')
  })

  it('matching is case- and accent-insensitive', () => {
    expect(normalise('Ärzte')).toBe('arzte')
    expect(score('arzte', { id: 'x', label: 'Ärzte' })).toBeGreaterThan(0)
    expect(score('ÄRZ', { id: 'x', label: 'ärzte' })).toBeGreaterThan(0)
  })

  it('exact and prefix matches outrank substring matches', () => {
    const items = [
      { id: 'sub', label: 'Rebalance' },
      { id: 'word', label: 'Main bank' },
      { id: 'prefix', label: 'Bank 2' },
      { id: 'exact', label: 'Bank' },
    ]
    expect(rank('bank', items).map((i) => i.id)).toEqual(['exact', 'prefix', 'word'])
    expect(rank('bal', items).map((i) => i.id)).toEqual(['sub'])
    expect(score('bank', { id: 'x', label: 'Bank' })).toBe(1000)
    expect(score('ban', { id: 'x', label: 'Bank' })).toBe(800)
    expect(score('ban', { id: 'x', label: 'Main bank' })).toBe(600)
    expect(score('mb', { id: 'x', label: 'Main bank' })).toBe(400)
    expect(score('ank', { id: 'x', label: 'Bank' })).toBe(200)
  })

  it('paths and synonyms match, a path below the label itself', () => {
    const groceries = { id: 'g', label: 'Groceries', path: 'Food › Groceries' }
    expect(score('food', groceries)).toBe(700)
    expect(score('food', { id: 'f', label: 'Food' })).toBeGreaterThan(score('food', groceries))
    expect(
      score('preferences', { id: 's', label: 'Settings', synonyms: ['Preferences'] }),
    ).toBeGreaterThan(0)
    expect(score('zzz', groceries)).toBe(0)
  })

  it('rank keeps the limit and is stable for equal scores', () => {
    const items = Array.from({ length: 10 }, (_, i) => ({
      id: String(i),
      label: `Bank ${String(i)}`,
    }))
    expect(rank('bank', items, 3).map((i) => i.id)).toEqual(['0', '1', '2'])
  })
})

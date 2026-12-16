// @vitest-environment node
import { describe, expect, it } from 'vitest'
import { entryGrid, place } from './entry-layout'

describe('entryGrid (FEAT-REGISTER 5.10)', () => {
  it('plain: fields in their columns, the second line right-aligned with the amount', () => {
    const g = entryGrid(['date', 'description', 'category', 'status', 'amount', 'balance'])
    expect([g.date, g.description, g.category, g.amount]).toEqual(['1', '2', '3', '5'])
    expect(g.number).toBeNull()
    expect(g.belowAmount).toBe('4 / 6')
    expect([g.lineAmount, g.trail]).toEqual(['5', '6'])
  })

  it('expert: the amount spans Debit and Credit; split lines use Number, R, Debit and Credit', () => {
    const g = entryGrid([
      'date',
      'number',
      'description',
      'category',
      'status',
      'debit',
      'credit',
      'balance',
    ])
    expect(g.amount).toBe('6 / 8')
    expect([g.action, g.reconcile, g.debit, g.credit]).toEqual(['2', '5', '6', '7'])
    expect(g.belowAmount).toBe('5 / 8')
  })

  it('a security: Shares holds the amount, Value the converted total', () => {
    const g = entryGrid(['date', 'description', 'category', 'shares', 'price', 'value', 'held'])
    expect([g.amount, g.value, g.lineAmount, g.trail]).toEqual(['4', '6', '6', '7'])
  })

  it('without a column after the amount there is no trail; Action falls back to Date', () => {
    const g = entryGrid(['date', 'description', 'category', 'amount'])
    expect(g.trail).toBeNull()
    expect(g.action).toBe('1')
  })

  it('place applies only in the columns layout', () => {
    expect(place('columns', '3', 2)).toEqual({ gridColumn: '3', gridRow: '2' })
    expect(place('stacked', '3', 2)).toEqual({})
    expect(place('columns', null, 1)).toEqual({})
  })
})

import { describe, expect, it } from 'vitest'
import {
  ACCOUNT_TYPES,
  ASSET_DEBT_TYPES,
  accountType,
  defaultDirection,
  iconFor,
  toStartingBalance,
  typeOf,
} from './account-types'

describe('account types', () => {
  it('FEAT-ACCOUNTS-AC1: eleven types in the spec order', () => {
    expect(ACCOUNT_TYPES.map((a) => `${a.class}/${a.kind}`)).toEqual([
      'asset/bank',
      'asset/cash',
      'asset/investment',
      'asset/receivable',
      'asset/other',
      'liability/credit_card',
      'liability/loan',
      'liability/payable',
      'liability/other',
      'expense/category',
      'income/category',
    ])
  })

  it('the setup flow uses the nine Accounts-group types', () => {
    expect(ASSET_DEBT_TYPES.map((a) => a.key)).toEqual([
      'bank',
      'cash',
      'investment',
      'receivable',
      'other_asset',
      'credit_card',
      'loan',
      'payable',
      'other_debt',
    ])
    expect(ASSET_DEBT_TYPES.every((a) => a.group === 'accounts')).toBe(true)
  })

  it('iconFor maps every type to its §1.1 icon', () => {
    const icons = ACCOUNT_TYPES.map((a) => iconFor(a).name)
    expect(icons).toEqual([
      'landmark',
      'wallet',
      'chart-line',
      'arrow-down-left',
      'circle-dot',
      'credit-card',
      'hand-coins',
      'arrow-up-right',
      'circle-dashed',
      'tag',
      'tag',
    ])
    expect(iconFor({ class: 'equity', kind: 'other' }).name).toBe('scale')
    expect(iconFor({ class: 'equity', kind: 'opening_balance' }).name).toBe('scale')
  })

  it('typeOf finds the type of a class and kind', () => {
    expect(typeOf('liability', 'other')?.key).toBe('other_debt')
    expect(typeOf('asset', 'other')?.key).toBe('other_asset')
    expect(typeOf('expense', 'category')?.key).toBe('spending')
    expect(typeOf('income', 'category')?.key).toBe('income')
    expect(typeOf('equity', 'other')).toBeNull()
  })

  it('FEAT-BOOK-CREATE-AC7: a Charge of 312.40 is -312.40; Money in keeps the sign; zero and empty are none', () => {
    expect(toStartingBalance('312.40', 'minus')).toBe('-312.40')
    expect(toStartingBalance('1250.00', 'plus')).toBe('1250.00')
    expect(toStartingBalance('-5', 'plus')).toBe('5')
    expect(toStartingBalance('0.00', 'plus')).toBeNull()
    expect(toStartingBalance(null, 'minus')).toBeNull()
    expect(defaultDirection(accountType('bank'))).toBe('plus')
    expect(defaultDirection(accountType('credit_card'))).toBe('minus')
    expect(defaultDirection(accountType('loan'))).toBe('minus')
  })
})

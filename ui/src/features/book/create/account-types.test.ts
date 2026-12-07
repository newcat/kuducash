import { describe, expect, it } from 'vitest'
import { ACCOUNT_TYPES, accountType, defaultDirection, toStartingBalance } from './account-types'

describe('account types for setup', () => {
  it('lists the nine Accounts-group types of FEAT-ACCOUNTS 1.1 in order', () => {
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
    ])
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

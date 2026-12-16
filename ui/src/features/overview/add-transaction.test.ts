// @vitest-environment node
import { describe, expect, it } from 'vitest'
import type { AccountDto } from '@/api/generated/types'
import { overviewFallback } from './add-transaction'

function acct(id: string, name: string, over: Partial<AccountDto> = {}): AccountDto {
  return {
    id,
    name,
    class: 'asset',
    kind: 'bank',
    commodity: 'eur',
    parent: null,
    placeholder: false,
    hidden: false,
    code: null,
    description: null,
    notes: null,
    last_statement: null,
    pending_statement: null,
    statement_ref: null,
    csv_layout_saved: false,
    forget_csv_layout: false,
    ...over,
  }
}

describe('overviewFallback', () => {
  it('FEAT-OVERVIEW-AC11: follows sidebar order (Checking before Wallet)', () => {
    const accounts = [acct('w', 'Wallet'), acct('c', 'Checking')]
    expect(overviewFallback(accounts, 'en')).toEqual({ kind: 'register', account: 'c' })
  })

  it('FEAT-OVERVIEW-AC11: skips hidden and placeholder Assets, then uses a child of a placeholder', () => {
    const accounts = [
      acct('a', 'Aaa', { hidden: true }),
      acct('b', 'Bbb', { placeholder: true }),
      acct('b1', 'Child', { parent: 'b' }),
      acct('z', 'Zzz'),
    ]
    expect(overviewFallback(accounts, 'en')).toEqual({ kind: 'register', account: 'b1' })
    expect(
      overviewFallback(
        accounts.filter((a) => a.id !== 'b1'),
        'en',
      ),
    ).toEqual({
      kind: 'register',
      account: 'z',
    })
  })

  it('FEAT-OVERVIEW-AC10: with no usable Asset account it offers Add an account', () => {
    const accounts = [
      acct('l', 'Card', { class: 'liability', kind: 'credit_card' }),
      acct('h', 'Old', { hidden: true }),
    ]
    expect(overviewFallback(accounts, 'en')).toEqual({ kind: 'add_account' })
    expect(overviewFallback([], 'en')).toEqual({ kind: 'add_account' })
  })
})

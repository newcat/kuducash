import { describe, expect, it } from 'vitest'
import type { AccountDto, CommodityDto } from '@/api/generated/types'
import { statementEligible } from './eligible'

const eur: CommodityDto = {
  id: 'c-eur',
  namespace: 'CURRENCY',
  symbol: 'EUR',
  name: 'Euro',
  scale: 2,
  is_currency: true,
}
const acme: CommodityDto = {
  ...eur,
  id: 'c-acme',
  namespace: 'NASDAQ',
  symbol: 'ACME',
  is_currency: false,
}
const account = (over: Partial<AccountDto>): AccountDto => ({
  id: 'a',
  name: 'A',
  class: 'asset',
  kind: 'bank',
  commodity: 'c-eur',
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
})

describe('statementEligible', () => {
  it('FEAT-IMPORT-BANK-AC1: bank, cash, card and loan accounts in a currency are eligible', () => {
    for (const kind of ['bank', 'cash', 'credit_card', 'loan'] as const) {
      expect(statementEligible(account({ kind }), [eur, acme])).toBe(true)
    }
  })

  it('FEAT-IMPORT-BANK-AC1: categories, investment accounts, groups and security accounts are not', () => {
    expect(statementEligible(account({ class: 'expense', kind: 'category' }), [eur])).toBe(false)
    expect(statementEligible(account({ kind: 'investment' }), [eur])).toBe(false)
    expect(statementEligible(account({ placeholder: true }), [eur])).toBe(false)
    expect(statementEligible(account({ commodity: 'c-acme' }), [eur, acme])).toBe(false)
    expect(statementEligible(account({ commodity: 'unknown' }), [eur])).toBe(false)
  })
})

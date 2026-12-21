// @vitest-environment node
import { describe, expect, it } from 'vitest'
import type { AccountDto, CommodityDto } from '@/api/generated/types'
import { statementEligible, targetAccountOptions } from './eligible'

const eur: CommodityDto = {
  id: 'c-eur',
  namespace: 'CURRENCY',
  symbol: 'EUR',
  name: 'Euro',
  scale: 2,
  is_currency: true,
  isin: null,
  price_provider: null,
  provider_params: [],
}
const acme: CommodityDto = {
  ...eur,
  id: 'c-acme',
  namespace: 'NASDAQ',
  symbol: 'ACME',
  is_currency: false,
  isin: null,
  price_provider: null,
  provider_params: [],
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

describe('targetAccountOptions', () => {
  it('FEAT-IMPORT-BANK-AC34: the target account dialog lists eligible accounts as tree options', () => {
    const accounts = [
      account({ id: 'banks', name: 'Banks', placeholder: true }),
      account({ id: 'giro', name: 'Giro', parent: 'banks' }),
      account({ id: 'old', name: 'Old', hidden: true }),
      account({ id: 'usd', name: 'Dollar', commodity: 'c-usd' }),
      account({ id: 'depot', name: 'Depot', commodity: 'c-acme' }),
    ]
    const usd = { ...eur, id: 'c-usd', symbol: 'USD' }
    const opts = targetAccountOptions(accounts, [eur, usd, acme], 'EUR', 'en')
    expect(opts.map((o) => [o.value, o.label, o.path, o.heading])).toEqual([
      ['banks', 'Banks', '', true],
      ['giro', 'Giro', 'Banks', undefined],
    ])
    expect(
      targetAccountOptions(accounts, [eur, usd, acme], undefined, 'en').map((o) => o.value),
    ).toEqual(['banks', 'giro', 'usd'])
  })
})

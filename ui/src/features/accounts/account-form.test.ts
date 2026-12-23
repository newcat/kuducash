// @vitest-environment node
import { describe, expect, it } from 'vitest'
import type { CommodityChoiceDto, CommodityDto } from '@/api/generated/types'
import { ACCOUNTS } from '@/test/book'
import { accountType, ACCOUNT_TYPES } from './account-types'
import {
  chooseType,
  currencyChoice,
  currencyAfterParent,
  currencyChoices,
  currencyValue,
  initialForm,
  showsStartingBalance,
  toDraft,
  toStartingBalanceDto,
  toUpdated,
  typesFor,
} from './account-form'

const byId = new Map(ACCOUNTS.map((a) => [a.id, a]))
const food = byId.get('food')!
const checking = byId.get('checking')!
const labels = { account_name: 'Starting balances', description: 'Starting balance' }

describe('account form', () => {
  it('FEAT-ACCOUNTS-AC5: choosing Bank account inside Food resets Inside to Top level', () => {
    const f = initialForm({ mode: 'create', parent: food, defaultCurrency: 'c-eur' })
    expect(f.parent).toBe('food')
    expect(f.cls).toBe('expense')
    const { form, parentReset } = chooseType(f, accountType('bank'), ACCOUNTS)
    expect(parentReset).toBe(true)
    expect(form.parent).toBeNull()
    expect(form.cls).toBe('asset')
    expect(form.kind).toBe('bank')
    // Within the class, the parent stays.
    const same = chooseType(
      initialForm({ mode: 'create', parent: checking, defaultCurrency: 'c-eur' }),
      accountType('cash'),
      ACCOUNTS,
    )
    expect(same.parentReset).toBe(false)
    expect(same.form.parent).toBe('checking')
  })

  it('typesFor a parent of class Expense offers only Spending category', () => {
    expect(typesFor(food, false).map((t) => t.key)).toEqual(['spending'])
    expect(typesFor(checking, false).map((t) => t.key)).toEqual([
      'bank',
      'cash',
      'investment',
      'receivable',
      'other_asset',
    ])
    expect(typesFor(null, false)).toEqual(ACCOUNT_TYPES)
  })

  it('FEAT-ACCOUNTS-AC4: starting balance Charge 312.40 becomes -312.40', () => {
    const f = chooseType(
      initialForm({ mode: 'create', defaultCurrency: 'c-eur' }),
      accountType('credit_card'),
      ACCOUNTS,
    ).form
    expect(f.direction).toBe('minus')
    const dto = toStartingBalanceDto(
      { ...f, name: 'Card', startingAmount: '312.40', asOf: '2026-11-01' },
      labels,
    )
    expect(dto).toEqual({ amount: '-312.40', as_of: '2026-11-01', labels })
    expect(toStartingBalanceDto({ ...f, startingAmount: '0' }, labels)).toBeNull()
    expect(toStartingBalanceDto({ ...f, startingAmount: null }, labels)).toBeNull()
  })

  it("default currency is the parent's commodity, else the book's", () => {
    const usd = { ...checking, id: 'us', commodity: 'c-usd' }
    expect(initialForm({ mode: 'create', parent: usd, defaultCurrency: 'c-eur' }).currency).toEqual(
      {
        kind: 'existing',
        id: 'c-usd',
      },
    )
    expect(initialForm({ mode: 'create', defaultCurrency: 'c-eur' }).currency).toEqual({
      kind: 'existing',
      id: 'c-eur',
    })
    expect(initialForm({ mode: 'create', category: true, defaultCurrency: 'c-eur' }).typeKey).toBe(
      'spending',
    )
  })

  it('toDraft trims and empties optional text to null; toUpdated keeps the id', () => {
    const f = {
      ...initialForm({ mode: 'create', defaultCurrency: 'c-eur' }),
      name: '  Checking ',
      code: ' ',
      description: 'Main account',
    }
    expect(toDraft(f)).toEqual({
      name: 'Checking',
      class: 'asset',
      kind: 'bank',
      commodity: { kind: 'existing', id: 'c-eur' },
      parent: null,
      placeholder: false,
      hidden: false,
      code: null,
      description: 'Main account',
      notes: null,
      statement_ref: null,
    })
    const edit = initialForm({ mode: 'edit', account: checking, defaultCurrency: 'c-eur' })
    const cash = chooseType(edit, accountType('cash'), ACCOUNTS).form
    expect(toUpdated(cash, checking)).toEqual({ ...checking, kind: 'cash' })
  })
})

const EUR: CommodityDto = {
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
const VWCE: CommodityDto = {
  id: 'c-vwce',
  namespace: 'XETRA',
  symbol: 'VWCE',
  name: 'Vanguard FTSE All-World',
  scale: 4,
  is_currency: false,
  isin: null,
  price_provider: null,
  provider_params: [],
}
const ISO = [
  { value: 'EUR', label: 'EUR — Euro' },
  { value: 'USD', label: 'USD — US Dollar' },
]

describe('currency choices', () => {
  it('a value stands for its choice and back', () => {
    for (const c of [
      { kind: 'existing', id: 'c-eur' },
      { kind: 'currency', code: 'USD' },
    ] as const) {
      expect(currencyChoice(currencyValue(c))).toEqual(c)
    }
  })

  it("a bank account offers the book's currencies, then the other ISO currencies", () => {
    const options = currencyChoices({
      mode: 'create',
      kind: 'bank',
      commodities: [EUR, VWCE],
      iso: ISO,
    })
    expect(options).toEqual([
      { value: 'e:c-eur', label: 'EUR — Euro' },
      { value: 'c:USD', label: 'USD — US Dollar' },
    ])
  })

  it("DOM-ACCOUNT rule 3: an investment account also offers the book's securities, with their exchange", () => {
    const options = currencyChoices({
      mode: 'create',
      kind: 'investment',
      commodities: [EUR, VWCE],
      iso: ISO,
    })
    expect(options.map((o) => o.value)).toEqual(['e:c-eur', 'e:c-vwce', 'c:USD'])
    expect(options[1]).toMatchObject({ label: 'VWCE — Vanguard FTSE All-World', hint: 'XETRA' })
  })

  it("editing offers only the book's commodities, no new ISO currency", () => {
    const options = currencyChoices({ mode: 'edit', kind: 'bank', commodities: [EUR], iso: ISO })
    expect(options.map((o) => o.value)).toEqual(['e:c-eur'])
  })
})

describe('starting balance (FEAT-ACCOUNTS 4)', () => {
  const eur = { kind: 'existing', id: 'c-eur' } as const
  const usd = { kind: 'currency', code: 'USD' } as const
  const vwce = { kind: 'existing', id: 'c-vwce' } as const
  it.each([
    ['create', 'asset', eur, true],
    ['create', 'asset', usd, true],
    ['create', 'liability', eur, true],
    ['create', 'asset', vwce, false],
    ['create', 'expense', eur, false],
    ['create', 'income', eur, false],
    ['create', 'equity', eur, false],
    ['edit', 'asset', eur, false],
  ] as const)('%s %s in %o: shown %s', (mode, cls, currency, shown) => {
    expect(showsStartingBalance(mode, { cls, currency }, [EUR, VWCE])).toBe(shown)
  })
})

describe('the currency under a new parent', () => {
  it('FEAT-COMMODITIES-AC11: a chosen security stays under another parent, a currency gives way', () => {
    const commodity = (id: string, is_currency: boolean) => ({ id, is_currency }) as CommodityDto
    const all = [commodity('c-eur', true), commodity('c-usd', true), commodity('c-vwce', false)]
    const after = (current: CommodityChoiceDto) => currencyAfterParent(current, checking, all)
    expect(after({ kind: 'existing', id: 'c-vwce' })).toEqual({ kind: 'existing', id: 'c-vwce' })
    expect(after({ kind: 'existing', id: 'c-usd' })).toEqual({ kind: 'existing', id: 'c-eur' })
    expect(after({ kind: 'currency', code: 'CHF' })).toEqual({ kind: 'existing', id: 'c-eur' })
  })
})

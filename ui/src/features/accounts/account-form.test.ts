import { describe, expect, it } from 'vitest'
import { ACCOUNTS } from '@/test/shell'
import { accountType, ACCOUNT_TYPES } from './account-types'
import {
  chooseType,
  initialForm,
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

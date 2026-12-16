// @vitest-environment node
import { describe, expect, it } from 'vitest'
import type { AccountDto } from '@/api/generated/types'
import {
  categoryActions,
  categoryOptions,
  createCategoryClass,
  defaultDirection,
  scopeAccountOptions,
} from './entry-options'

function acct(id: string, over: Partial<AccountDto> = {}): AccountDto {
  return {
    id,
    name: id,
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

const t = (k: string) => k
const accounts = [
  acct('Checking'),
  acct('Savings'),
  acct('Old', { hidden: true }),
  acct('Visa', { class: 'liability', kind: 'credit_card' }),
  acct('Food', { class: 'expense', kind: 'category', placeholder: true }),
  acct('Groceries', { class: 'expense', kind: 'category', parent: 'Food' }),
  acct('Salary', { class: 'income', kind: 'category' }),
  acct('Opening', { class: 'equity', kind: 'opening_balance' }),
]

describe('entry options', () => {
  it('plain mode lists categories first, then accounts, as tree options, without self; placeholders are headings', () => {
    const opts = categoryOptions(accounts, {
      self: new Set(['Checking']),
      expert: false,
      language: 'en',
      t,
    })
    expect(opts.map((o) => [o.label, o.path, o.heading, o.group])).toEqual([
      ['Food', '', true, 'shell.tree.group.categories'],
      ['Groceries', 'Food', undefined, 'shell.tree.group.categories'],
      ['Salary', '', undefined, 'shell.tree.group.categories'],
      ['Old', '', undefined, 'shell.tree.group.accounts'],
      ['Savings', '', undefined, 'shell.tree.group.accounts'],
      ['Visa', '', undefined, 'shell.tree.group.accounts'],
    ])
  })

  it('hidden accounts are untilTyped with the Hidden hint', () => {
    const old = categoryOptions(accounts, {
      self: new Set(),
      expert: false,
      language: 'en',
      t,
    }).find((o) => o.value === 'Old')
    expect(old?.untilTyped).toBe(true)
    expect(old?.hint).toBe('register.entry.hidden')
  })

  it('expert mode follows the sidebar classes and includes equity', () => {
    const opts = categoryOptions(accounts, {
      self: new Set(['Checking']),
      expert: true,
      language: 'en',
      t,
    })
    expect(opts.filter((o) => !o.heading).map((o) => o.value)).toEqual([
      'Old',
      'Savings',
      'Visa',
      'Opening',
      'Salary',
      'Groceries',
    ])
  })

  it('FEAT-REGISTER-AC4: a credit card defaults to minus (Charge); an asset to minus (Money out); income to plus', () => {
    expect(defaultDirection(acct('Visa', { class: 'liability', kind: 'credit_card' }))).toBe(
      'minus',
    )
    expect(defaultDirection(acct('Loan', { class: 'liability', kind: 'loan' }))).toBe('plus')
    expect(defaultDirection(acct('Checking'))).toBe('minus')
    expect(defaultDirection(acct('Groceries', { class: 'expense', kind: 'category' }))).toBe('plus')
    expect(defaultDirection(acct('Salary', { class: 'income', kind: 'category' }))).toBe('plus')
    expect(defaultDirection(acct('Eq', { class: 'equity', kind: 'other' }))).toBe('plus')
  })

  it('FEAT-REGISTER-AC20: Money out in an asset register creates an expense category; Money in an income one', () => {
    expect(createCategoryClass(acct('Checking'), 'minus')).toBe('expense')
    expect(createCategoryClass(acct('Checking'), 'plus')).toBe('income')
    expect(createCategoryClass(acct('Visa', { class: 'liability' }), 'minus')).toBe('expense')
    expect(createCategoryClass(acct('G', { class: 'expense', kind: 'category' }), 'plus')).toBe(
      'expense',
    )
    expect(createCategoryClass(acct('S', { class: 'income', kind: 'category' }), 'plus')).toBe(
      'income',
    )
  })

  it('FEAT-REGISTER-AC20: inline create follows what the list shows: paths match, headings do not', () => {
    const options = [
      { value: 'exp', label: 'Expenses', path: '', heading: true },
      { value: 'liab', label: 'Liability', path: 'Expenses' },
    ]
    const ids = (q: string) => categoryActions(q, options, t).map((a) => a.id)
    expect(ids('expenses')).toEqual(['dialog'])
    expect(ids('Expenses › Liab')).toEqual(['dialog'])
    expect(ids('Coffee')).toEqual(['inline', 'dialog'])
    expect(ids('Expenses')).toEqual(['dialog'])
    expect(categoryActions('Exp', [options[0] as (typeof options)[0]], t).map((a) => a.id)).toEqual(
      ['inline', 'dialog'],
    )
  })

  it('FEAT-REGISTER-AC21: scope account options exclude placeholders', () => {
    const opts = scopeAccountOptions(accounts, new Set(['Food', 'Groceries']), 'en')
    expect(opts.filter((o) => !o.heading).map((o) => o.value)).toEqual(['Groceries'])
    expect(opts.map((o) => [o.label, o.path, o.heading])).toEqual([
      ['Food', '', true],
      ['Groceries', 'Food', undefined],
    ])
  })
})

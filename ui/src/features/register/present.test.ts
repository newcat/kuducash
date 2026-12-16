// @vitest-environment node
import { describe, expect, it } from 'vitest'
import type { AccountDto, RegisterEntryDto, SplitDto } from '@/api/generated/types'
import en from '@/i18n/locales/en.json'
import { ALLOWED_KEYS, expectNoForbiddenTerm } from '@/test/terms'
import { createKuduCashI18n } from '@/i18n'
import {
  amountTone,
  categoryCell,
  directionsFor,
  registerColumns,
  rowAccount,
  statusIcon,
} from './present'

function account(
  id: string,
  name: string,
  cls: AccountDto['class'],
  kind: AccountDto['kind'],
  parent: string | null = null,
): AccountDto {
  return {
    id,
    name,
    class: cls,
    kind,
    commodity: 'eur',
    parent,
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
  }
}

const checking = account('chk', 'Checking', 'asset', 'bank')
const card = account('card', 'Visa', 'liability', 'credit_card')
const loan = account('loan', 'Car loan', 'liability', 'loan')
const food = account('food', 'Food', 'expense', 'category')
const groceries = account('gro', 'Groceries', 'expense', 'category', 'food')
const dining = account('din', 'Dining', 'expense', 'category', 'food')
const salary = account('sal', 'Salary', 'income', 'category')
const opening = account('open', 'Opening balances', 'equity', 'opening_balance')
const savings = account('sav', 'Savings', 'asset', 'bank')
const all = new Map(
  [checking, card, loan, food, groceries, dining, salary, opening, savings].map((a) => [a.id, a]),
)

function split(acc: string, amount: string): SplitDto {
  return {
    id: `s-${acc}`,
    account: acc,
    value: amount,
    amount,
    memo: '',
    action: null,
    reconcile: { kind: 'not_reconciled' },
    bank_ref: null,
  }
}

function entry(splits: SplitDto[]): RegisterEntryDto {
  return {
    transaction: {
      id: 't',
      currency: 'eur',
      post_date: '2026-03-01',
      entered_at: '2026-03-01T00:00:00Z',
      number: null,
      description: 'x',
      notes: null,
      splits,
      void: null,
    },
    amounts: [],
    balance: null,
    status: 'not_reconciled',
    voided_amounts: [],
    lines: [],
    security: null,
  }
}

const i18n = createKuduCashI18n('en')
const t = (key: string, named?: Record<string, unknown>): string =>
  named ? i18n.global.t(key, named) : i18n.global.t(key)
const scope = (...ids: string[]) => new Set(ids)

describe('register presentation', () => {
  it('FEAT-REGISTER-AC5: an expense register labels + as Spent and − as Refund, untinted', () => {
    const d = directionsFor(food)
    expect(t(d.plus)).toBe('Spent')
    expect(t(d.minus)).toBe('Refund')
    expect(amountTone(food, '42.50')).toBe('text')
    expect(amountTone(food, '-42.50')).toBe('text')
  })

  it('FEAT-REGISTER-AC4: a credit card labels + Payment and − Charge', () => {
    const d = directionsFor(card)
    expect([t(d.plus), t(d.minus)]).toEqual(['Payment', 'Charge'])
    expect([t(directionsFor(loan).plus), t(directionsFor(loan).minus)]).toEqual([
      'Paid',
      'Borrowed',
    ])
    expect([t(directionsFor(checking).plus), t(directionsFor(checking).minus)]).toEqual([
      'Money in',
      'Money out',
    ])
    expect([t(directionsFor(salary).plus), t(directionsFor(salary).minus)]).toEqual([
      'Received',
      'Returned',
    ])
    expect([t(directionsFor(opening).plus), t(directionsFor(opening).minus)]).toEqual([
      'Increase',
      'Decrease',
    ])
  })

  it('money in is tinted only in asset and liability registers', () => {
    expect(amountTone(checking, '10')).toBe('positive')
    expect(amountTone(checking, '-10')).toBe('text')
    expect(amountTone(checking, '0')).toBe('text')
    expect(amountTone(card, '312.40')).toBe('positive')
    expect(amountTone(salary, '10')).toBe('text')
    expect(amountTone(opening, '10')).toBe('text')
  })

  it('FEAT-REGISTER-AC30: a split transaction reads Several categories (3)', () => {
    const e = entry([
      split('chk', '-30'),
      split('gro', '10'),
      split('din', '10'),
      split('food', '10'),
    ])
    expect(categoryCell(e, scope('chk'), all, false, t)).toEqual({
      text: 'Several categories (3)',
      tooltip: null,
    })
  })

  it('Several accounts when the other splits are not all categories', () => {
    const e = entry([split('chk', '-30'), split('gro', '10'), split('sav', '20')])
    expect(categoryCell(e, scope('chk'), all, false, t).text).toBe('Several accounts (2)')
  })

  it('one other account shows its name with the parent path as tooltip', () => {
    const e = entry([split('chk', '-10'), split('gro', '10')])
    expect(categoryCell(e, scope('chk'), all, false, t)).toEqual({
      text: 'Groceries',
      tooltip: 'Food › Groceries',
    })
    const top = entry([split('chk', '-10'), split('sal', '10')])
    expect(categoryCell(top, scope('chk'), all, false, t)).toEqual({
      text: 'Salary',
      tooltip: null,
    })
  })

  it('FEAT-ACCOUNTS-AC20: a starting-balance transaction reads Starting balance in plain mode', () => {
    const e = entry([split('chk', '100'), split('open', '-100')])
    expect(categoryCell(e, scope('chk'), all, false, t).text).toBe('Starting balance')
    expect(categoryCell(e, scope('chk'), all, true, t).text).toBe('Opening balances')
  })

  it('expert mode shows the full name or – split transaction –', () => {
    const one = entry([split('chk', '-10'), split('gro', '10')])
    expect(categoryCell(one, scope('chk'), all, true, t)).toEqual({
      text: 'Food › Groceries',
      tooltip: null,
    })
    const many = entry([split('chk', '-20'), split('gro', '10'), split('din', '10')])
    expect(categoryCell(many, scope('chk'), all, true, t).text).toBe('– split transaction –')
  })

  it('transfer inside the scope reads Within these accounts', () => {
    const e = entry([split('gro', '-10'), split('din', '10')])
    expect(categoryCell(e, scope('food', 'gro', 'din'), all, false, t).text).toBe(
      'Within these accounts',
    )
  })

  it('rowAccount is the one scope account of a row, or null', () => {
    const e = entry([split('gro', '-10'), split('din', '10')])
    expect(rowAccount(e, scope('food', 'gro', 'din'))).toBeNull()
    expect(rowAccount(e, scope('gro'))).toBe('gro')
    const twice = entry([split('chk', '-5'), split('chk', '-5'), split('gro', '10')])
    expect(rowAccount(twice, scope('chk'))).toBe('chk')
  })

  it('status icons: none, check, lock', () => {
    expect(statusIcon('not_reconciled').icon).toBeNull()
    expect(statusIcon('cleared').icon).toBe('check')
    expect(statusIcon('reconciled').icon).toBe('lock')
    expect(t(statusIcon('cleared').label)).toBe('Cleared')
    expect(t(statusIcon('reconciled').label)).toBe('Reconciled')
  })

  it('columns: plain currency, expert, security, sub-accounts, mixed', () => {
    const base = {
      expert: false,
      security: false,
      category: true,
      numbers: false,
      subaccounts: false,
      mixed: false,
    }
    expect(registerColumns(base)).toEqual(['date', 'description', 'category', 'amount', 'balance'])
    expect(registerColumns({ ...base, category: false, numbers: true })).toEqual([
      'date',
      'number',
      'description',
      'category',
      'status',
      'amount',
      'balance',
    ])
    expect(registerColumns({ ...base, expert: true, category: false })).toEqual([
      'date',
      'description',
      'category',
      'status',
      'debit',
      'credit',
      'balance',
    ])
    expect(registerColumns({ ...base, category: false, security: true })).toEqual([
      'date',
      'description',
      'category',
      'shares',
      'price',
      'value',
      'held',
    ])
    expect(registerColumns({ ...base, category: false, security: true, expert: true })).toEqual([
      'date',
      'description',
      'category',
      'shares',
      'price',
      'debit',
      'credit',
      'held',
    ])
    expect(registerColumns({ ...base, subaccounts: true, mixed: true })).toEqual([
      'date',
      'description',
      'account',
      'category',
      'amount',
    ])
  })

  it('FEAT-REGISTER-AC30: no register key contains a plain-mode forbidden term', () => {
    const texts: string[] = []
    const walk = (o: unknown) => {
      if (typeof o === 'string') texts.push(o)
      else if (o && typeof o === 'object') Object.values(o).forEach(walk)
    }
    walk((en as Record<string, unknown>).register)
    expect(texts.length).toBeGreaterThan(0)
    // Expert-only copy sits under keys ending in `.expert` and is exempt.
    const plain: string[] = []
    const collect = (o: unknown, key: string) => {
      if (typeof o === 'string') {
        if (!key.endsWith('.expert') && !ALLOWED_KEYS.includes(key)) plain.push(o)
      } else if (o && typeof o === 'object') {
        for (const [k, v] of Object.entries(o)) collect(v, `${key}.${k}`)
      }
    }
    collect((en as Record<string, unknown>).register, 'register')
    for (const s of plain) expectNoForbiddenTerm(s)
  })
})

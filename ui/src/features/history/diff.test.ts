// @vitest-environment node
import { describe, expect, it } from 'vitest'
import type {
  AccountDto,
  ChangeViewDto,
  CommodityDto,
  DeletedRefDto,
  EntityStateDto,
  SplitDto,
  TransactionDto,
} from '@/api/generated/types'
import { createKuduCashI18n } from '@/i18n'
import type { FormatContext, Translate } from '@/i18n/context'
import { diffChange, fieldText, type DiffContext, type FieldDiff } from './diff'

const i18n = createKuduCashI18n('en')
const t: Translate = (key, params) => i18n.global.t(key, params ?? {})
const fmt: FormatContext = {
  language: 'en',
  formats: 'en-US',
  dateFormat: 'region',
  firstDay: 'region',
  defaultCurrency: 'EUR',
}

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

function account(id: string, name: string, o: Partial<AccountDto> = {}): AccountDto {
  return {
    id,
    name,
    class: 'expense',
    kind: 'category',
    commodity: EUR.id,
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
    ...o,
  }
}

const checking = account('checking', 'Checking', { class: 'asset', kind: 'bank' })
const groceries = account('groceries', 'Groceries')
const household = account('household', 'Household', { placeholder: true })
const eating = account('eating', 'Eating out')

function ctx(o: Partial<DiffContext> = {}): DiffContext {
  return {
    accounts: new Map([checking, groceries, household, eating].map((a) => [a.id, a])),
    commodities: new Map([[EUR.id, EUR]]),
    deleted: [],
    expert: false,
    ...o,
  }
}

function split(id: string, acc: string, amount: string, o: Partial<SplitDto> = {}): SplitDto {
  return {
    id,
    account: acc,
    value: amount,
    amount,
    memo: '',
    action: null,
    reconcile: { kind: 'not_reconciled' },
    bank_ref: null,
    ...o,
  }
}

function txn(o: Partial<TransactionDto> = {}): TransactionDto {
  return {
    id: 't1',
    currency: EUR.id,
    post_date: '2026-12-01',
    entered_at: '2026-12-01T09:00:00Z',
    number: null,
    description: 'REWE Markt',
    notes: null,
    splits: [split('s1', 'groceries', '42.50'), split('s2', 'checking', '-42.50')],
    void: null,
    ...o,
  }
}

const tx = (state: TransactionDto): EntityStateDto => ({ entity: 'transaction', state })
const acc = (state: AccountDto): EntityStateDto => ({ entity: 'account', state })

function change(
  before: EntityStateDto | null,
  after: EntityStateDto | null,
  shown: { before?: [string, string][]; after?: [string, string][] } = {},
): ChangeViewDto {
  const state = (after ?? before) as EntityStateDto
  return {
    entity: { kind: 'transaction', id: (state.state as { id: string }).id },
    before,
    after,
    derived_from: null,
    before_shown: (shown.before ?? []).map(([split, amount]) => ({ split, amount })),
    after_shown: (shown.after ?? []).map(([split, amount]) => ({ split, amount })),
  }
}

/** Each field row as "label: before → after" in English. */
function rows(d: FieldDiff): string[] {
  const text = (v: Parameters<typeof fieldText>[0] | null) => (v ? fieldText(v, t, fmt) : '–')
  return [
    ...d.fields.map((f) => `${t(f.label)}: ${text(f.before)} → ${text(f.after)}`),
    ...d.lines.map(
      (l) =>
        `${l.status} ${fieldText(l.account, t, fmt)}: ${l.fields
          .map((f) => `${t(f.label)} ${text(f.before)} → ${text(f.after)}`)
          .join('; ')}`,
    ),
  ]
}

const shown4250: [string, string][] = [
  ['s1', '42.50'],
  ['s2', '-42.50'],
]
const shown4500: [string, string][] = [
  ['s1', '45.00'],
  ['s2', '-45.00'],
]

describe('field diffs', () => {
  it('FEAT-HISTORY-AC2: a changed amount shows only the lines whose amount changed', () => {
    const after = txn({
      splits: [split('s1', 'groceries', '45.00'), split('s2', 'checking', '-45.00')],
    })
    const d = diffChange(
      change(tx(txn()), tx(after), { before: shown4250, after: shown4500 }),
      ctx(),
    )
    expect(d.kind).toBe('changed')
    expect(rows(d)).toEqual([
      'changed Groceries: Amount Spent €42.50 → Spent €45.00',
      'changed Checking: Amount Money out €42.50 → Money out €45.00',
    ])
  })

  it('FEAT-HISTORY: a changed transaction lists "Note", and a line its "Memo"', () => {
    const after = txn({
      notes: 'Weekly',
      splits: [
        split('s1', 'groceries', '42.50', { memo: 'milk' }),
        split('s2', 'checking', '-42.50'),
      ],
    })
    const d = diffChange(
      change(tx(txn()), tx(after), { before: shown4250, after: shown4250 }),
      ctx(),
    )
    expect(rows(d)).toEqual(['Note: – → Weekly', 'changed Groceries: Memo – → milk'])
    const de = createKuduCashI18n('de')
    expect(de.global.t('history.field.notes')).toBe('Notiz')
    expect(de.global.t('history.field.memo')).toBe('Memo')
  })

  it('FEAT-HISTORY-AC2: a creation lists the fields with a value and both lines', () => {
    const d = diffChange(change(null, tx(txn()), { after: shown4250 }), ctx())
    expect(d.kind).toBe('created')
    expect(rows(d)).toEqual([
      'Date: – → Dec 1, 2026',
      'Description: – → REWE Markt',
      'added Groceries: Amount – → Spent €42.50',
      'added Checking: Amount – → Money out €42.50',
    ])
  })

  it('FEAT-HISTORY-AC3: a void shows Voided no → yes with the reason', () => {
    const voided = txn({
      void: { reason: 'Duplicate', voided_at: '2026-12-02T09:00:00Z', originals: [] },
      splits: [split('s1', 'groceries', '0'), split('s2', 'checking', '0')],
    })
    const d = diffChange(
      change(tx(txn()), tx(voided), {
        before: shown4250,
        after: [
          ['s1', '0'],
          ['s2', '0'],
        ],
      }),
      ctx(),
    )
    expect(rows(d).slice(0, 2)).toEqual(['Voided: No → Yes', 'Reason: – → Duplicate'])
  })

  it('FEAT-HISTORY-AC8: a rename shows Name Food → Groceries, and a move shows Parent (top level) → Household', () => {
    const food = account('groceries', 'Food')
    expect(rows(diffChange(change(acc(food), acc(groceries)), ctx()))).toEqual([
      'Name: Food → Groceries',
    ])
    const moved = account('groceries', 'Groceries', { parent: 'household' })
    expect(rows(diffChange(change(acc(groceries), acc(moved)), ctx()))).toEqual([
      'Parent: (top level) → Household',
    ])
  })

  it('FEAT-COMMODITIES-AC21: a security shows its old and new name, ISIN and exchange', () => {
    const fund: CommodityDto = {
      ...EUR,
      id: 'c-vwce',
      namespace: 'OTHER',
      symbol: 'VWCE',
      name: 'All-World',
      scale: 4,
      is_currency: false,
    }
    const com = (state: CommodityDto): EntityStateDto => ({ entity: 'commodity', state })
    const after = { ...fund, namespace: 'XETRA', name: 'FTSE All-World', isin: 'IE00BK5BQT80' }
    expect(rows(diffChange(change(com(fund), com(after)), ctx()))).toEqual([
      'Name: All-World → FTSE All-World',
      'ISIN: – → IE00BK5BQT80',
      'Exchange: — → XETRA',
    ])
    expect(rows(diffChange(change(com(after), com(fund)), ctx()))).toContain('Exchange: XETRA → —')
    // A creation lists only the fields with a value.
    expect(rows(diffChange(change(null, com(fund)), ctx()))).toEqual([
      'Name: – → All-World',
      'Symbol: – → VWCE',
      'Decimal places: – → 4',
    ])
    expect(rows(diffChange(change(null, com(EUR)), ctx()))).toEqual([
      'Symbol: – → EUR',
      'Decimal places: – → 2',
    ])
  })

  it('csv_layout_history_field: expert history shows the CSV layout as Saved when it appears', () => {
    const before = account('groceries', 'Groceries')
    const after = { ...before, csv_layout_saved: true }
    expect(rows(diffChange(change(acc(before), acc(after)), ctx({ expert: true })))).toEqual([
      'CSV layout: – → Saved',
    ])
    expect(rows(diffChange(change(acc(after), acc(before)), ctx({ expert: true })))).toEqual([
      'CSV layout: Saved → –',
    ])
    expect(rows(diffChange(change(acc(before), acc(after)), ctx()))).toEqual([])
  })

  it('FEAT-IMPORT-BANK-AC22: expert history shows the statement account number and the bank reference', () => {
    const before = account('groceries', 'Groceries')
    const after = { ...before, statement_ref: 'DE02 1203' }
    expect(rows(diffChange(change(acc(before), acc(after)), ctx({ expert: true })))).toEqual([
      'Statement account number: – → DE02 1203',
    ])
    expect(rows(diffChange(change(acc(before), acc(after)), ctx()))).toEqual([])
    const imported = txn({
      splits: [
        split('s1', 'groceries', '42.50'),
        split('s2', 'checking', '-42.50', { bank_ref: 'REF-9' }),
      ],
    })
    const r = rows(
      diffChange(change(null, tx(imported), { after: shown4250 }), ctx({ expert: true })),
    )
    expect(r.some((row) => row.includes('Bank reference – → REF-9'))).toBe(true)
    const plain = rows(diffChange(change(null, tx(imported), { after: shown4250 }), ctx()))
    expect(plain.some((row) => row.includes('Bank reference'))).toBe(false)
  })

  it("FEAT-HISTORY-AC9: a deleted account reads 'Coffee (deleted)'", () => {
    const deleted: DeletedRefDto[] = [
      { entity: { kind: 'account', id: 'coffee' }, name: 'Coffee', account: null },
    ]
    const before = txn({
      splits: [split('s1', 'coffee', '3.20'), split('s2', 'checking', '-3.20')],
    })
    const after = txn({ splits: [split('s1', 'eating', '3.20'), split('s2', 'checking', '-3.20')] })
    const shownBefore: [string, string][] = [
      ['s1', '3.20'],
      ['s2', '-3.20'],
    ]
    const d = diffChange(
      change(tx(before), tx(after), { before: shownBefore, after: shownBefore }),
      ctx({ deleted }),
    )
    expect(rows(d)).toEqual([
      'changed Eating out: Account or category Coffee (deleted) → Eating out',
    ])
  })

  it('a reversed sign on the same accounts is a changed amount (Spent → Refund)', () => {
    const after = txn({
      splits: [split('s1', 'groceries', '-42.50'), split('s2', 'checking', '42.50')],
    })
    const d = diffChange(
      change(tx(txn()), tx(after), {
        before: shown4250,
        after: [
          ['s1', '-42.50'],
          ['s2', '42.50'],
        ],
      }),
      ctx(),
    )
    expect(rows(d)).toEqual([
      'changed Groceries: Amount Spent €42.50 → Refund €42.50',
      'changed Checking: Amount Money out €42.50 → Money in €42.50',
    ])
  })

  it("a deleted account's line uses its own currency and direction", () => {
    const USD: CommodityDto = { ...EUR, id: 'c-usd', symbol: 'USD', name: 'Dollar' }
    const trip = account('trip', 'Trip', { commodity: USD.id })
    const deleted: DeletedRefDto[] = [
      { entity: { kind: 'account', id: 'trip' }, name: 'Trip', account: trip },
    ]
    const before = txn({
      splits: [
        split('s1', 'trip', '10.00', { amount: '11.00' }),
        split('s2', 'checking', '-10.00'),
      ],
    })
    const d = diffChange(
      change(tx(before), null, {
        before: [
          ['s1', '11.00'],
          ['s2', '-10.00'],
        ],
      }),
      ctx({ deleted, commodities: new Map([EUR, USD].map((c) => [c.id, c])) }),
    )
    // Intl puts a no-break space between the code and the amount.
    expect(rows(d)).toContainEqual(
      expect.stringMatching(/^removed Trip \(deleted\): Amount Spent USD\s11\.00 → –$/),
    )
  })

  it('lines are matched by split id: a new split is an added line', () => {
    const after = txn({
      splits: [
        split('s1', 'groceries', '40.00'),
        split('s3', 'eating', '2.50'),
        split('s2', 'checking', '-42.50'),
      ],
    })
    const d = diffChange(
      change(tx(txn()), tx(after), {
        before: shown4250,
        after: [
          ['s1', '40.00'],
          ['s3', '2.50'],
          ['s2', '-42.50'],
        ],
      }),
      ctx(),
    )
    expect(d.lines.map((l) => [l.status, fieldText(l.account, t, fmt)])).toEqual([
      ['changed', 'Groceries'],
      ['added', 'Eating out'],
    ])
  })

  it('Currency appears only in expert mode or when changed', () => {
    const created = (expert: boolean) =>
      rows(diffChange(change(null, tx(txn()), { after: shown4250 }), ctx({ expert })))
    expect(created(false).some((r) => r.startsWith('Currency'))).toBe(false)
    expect(created(true)).toContain('Currency: – → EUR')
  })

  it('FEAT-HISTORY-AC18: expert lines show Debit and Credit, plus reconciled_on and entered_at', () => {
    const reconciled = txn({
      splits: [
        split('s1', 'groceries', '42.50'),
        split('s2', 'checking', '-42.50', { reconcile: { kind: 'reconciled', on: '2026-12-05' } }),
      ],
    })
    const r = rows(
      diffChange(change(null, tx(reconciled), { after: shown4250 }), ctx({ expert: true })),
    )
    // The time is in the device's zone; 09:00 UTC is Dec 1 from UTC−9 to UTC+14.
    expect(r.some((row) => /^Entered: – → Dec 1, 2026, \d/.test(row))).toBe(true)
    expect(r).toContain('added Groceries: Value – → €42.50 Debit')
    expect(r).toContain(
      'added Checking: Value – → €42.50 Credit; Status – → Reconciled; Reconciled on – → Dec 5, 2026',
    )
  })
})

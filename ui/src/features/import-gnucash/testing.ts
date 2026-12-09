import type {
  AdjustmentDto,
  ImportCheckDto,
  ImportReportDto,
  ProblemDto,
} from '@/api/generated/types'

/** Builders for the import's DTOs in tests. */
export function aReport(over: Partial<ImportReportDto> = {}): ImportReportDto {
  return {
    file_name: 'Household.gnucash',
    format: 'gnucash_xml_compressed',
    imported_at: null,
    counts: {
      accounts: 5,
      categories: 3,
      transactions: 40,
      prices: 2,
      securities: 0,
      first_date: '2024-01-03',
      last_date: '2024-12-30',
    },
    suggested_name: 'Household',
    suggested_currency: 'EUR',
    adjustments: [],
    not_imported: [],
    split_action_as_number: false,
    may_be_open: false,
    balances_checked: null,
    ...over,
  }
}

export function aCheck(over: Partial<ImportCheckDto> = {}): ImportCheckDto {
  return { ready: true, report: aReport(), counts_by_kind: [], ...over }
}

export function aProblem(over: Partial<ProblemDto> = {}): ProblemDto {
  return {
    kind: 'unbalanced',
    item: { type: 'transaction', date: '2004-05-12', description: 'Rent' },
    account: ['Checking'],
    amount: null,
    codes: [],
    off: { amount: '0.50', commodity: 'EUR' },
    ...over,
  }
}

export function anAdjustment(over: Partial<AdjustmentDto> = {}): AdjustmentDto {
  return {
    kind: 'name_cleaned',
    item: { type: 'account', path: ['Expenses', 'Groceries'] },
    from: 'Groceries ',
    to: 'Groceries',
    ...over,
  }
}

/** A blocked check whose counts match `problems`. */
export function blockedCheck(problems: readonly ProblemDto[]): ImportCheckDto {
  const counts = new Map<string, number>()
  for (const p of problems) counts.set(p.kind, (counts.get(p.kind) ?? 0) + 1)
  return {
    ready: false,
    report: aReport(),
    counts_by_kind: [...counts.entries()].map(([kind, count]) => ({ kind, count })),
  }
}

/** The six problems of FEAT-IMPORT-GNUCASH-AC19, in the core's order. */
export const AC19_PROBLEMS: readonly ProblemDto[] = [
  aProblem(),
  aProblem({
    item: { type: 'transaction', date: '2004-06-01', description: 'Single' },
    off: { amount: '10.00', commodity: 'EUR' },
  }),
  aProblem({
    kind: 'inexact',
    item: { type: 'transaction', date: '2004-07-01', description: 'Odd value' },
    off: null,
    amount: null,
  }),
  aProblem({
    kind: 'opposite_signs',
    item: { type: 'transaction', date: '2004-08-01', description: 'Shares' },
    account: ['Broker'],
    amount: { amount: '100.00', commodity: 'EUR' },
    off: null,
  }),
  aProblem({
    kind: 'post_date_out_of_range',
    item: { type: 'transaction', date: null, description: 'Old' },
    off: null,
  }),
  aProblem({
    kind: 'income_expense_in_security',
    item: { type: 'account', path: ['Fees'] },
    account: null,
    off: null,
  }),
]

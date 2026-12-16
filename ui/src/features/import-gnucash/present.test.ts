// @vitest-environment node
import { describe, expect, it } from 'vitest'
import type { FormatContext } from '@/i18n/context'
import { createKuduCashI18n } from '@/i18n'
import { expectNoForbiddenTerm } from '@/test/terms'
import {
  PROBLEM_KINDS,
  adjustmentLine,
  notImportedLine,
  problemLine,
  type PresentContext,
} from './present'
import { AC19_PROBLEMS, aProblem, anAdjustment } from './testing'

const format: FormatContext = {
  language: 'en',
  formats: 'en-US',
  dateFormat: 'region',
  firstDay: 'region',
  defaultCurrency: null,
}

function context(expert: boolean): PresentContext {
  const i18n = createKuduCashI18n('en')
  const t = i18n.global.t as (k: string, p?: Record<string, string>) => string
  return { t: (k, p) => t(k, p ?? {}), format, expert }
}

/** Every adjustment kind the core reports (AdjustmentKind::code). */
const ADJUSTMENT_KINDS = [
  'namespace_changed',
  'symbol_changed',
  'symbol_deduplicated',
  'security_name_missing',
  'security_name_shortened',
  'scale_changed',
  'kind_to_other',
  'second_opening_balance',
  'trading_account',
  'moved_to_top',
  'name_cleaned',
  'name_empty',
  'name_deduplicated',
  'placeholder_with_splits',
  'account_name_shortened',
  'account_code_shortened',
  'account_description_shortened',
  'number_shortened',
  'description_shortened',
  'memo_shortened',
  'action_shortened',
  'entered_at_missing',
  'reconcile_date_missing',
  'void_reason_empty',
  'void_originals_missing',
  'empty_transaction_skipped',
  'prices_merged',
  'price_rounded',
  'price_skipped',
  'bank_ref_shortened',
]
const NOT_IMPORTED_KINDS = [
  'scheduled',
  'budgets',
  'business',
  'lots',
  'links',
  'online',
  'account_options',
  'quote_settings',
  'book_options',
  'report_settings',
]

describe('the texts of the check', () => {
  it('FEAT-IMPORT-GNUCASH-AC31: plain mode uses accounts and categories and no forbidden term', () => {
    const c = context(false)
    const texts = [
      ...ADJUSTMENT_KINDS.map((kind) =>
        adjustmentLine(anAdjustment({ kind, from: 'asset', to: 'liability' }), c),
      ),
      ...PROBLEM_KINDS.map((kind) => problemLine(aProblem({ kind, codes: ['DEM'] }), c)),
      ...NOT_IMPORTED_KINDS.map((kind) => notImportedLine({ kind, count: 3 }, c)),
      c.t(`import.problem_kind.income_expense_in_security`),
    ]
    for (const text of texts) {
      expect(text).not.toMatch(/import\.|\{|\}/)
      expectNoForbiddenTerm(text)
    }
    expect(problemLine(aProblem({ kind: 'income_expense_in_security' }), c)).toContain(
      'A category holds a security',
    )
  })

  it('expert mode adds the GnuCash type and the class names', () => {
    const plain = context(false)
    const expert = context(true)
    const kind = anAdjustment({ kind: 'kind_to_other', from: 'BANK', to: null })
    expect(adjustmentLine(kind, plain)).not.toContain('BANK')
    expect(adjustmentLine(kind, expert)).toContain('GnuCash type BANK')
    const moved = anAdjustment({
      kind: 'moved_to_top',
      item: { type: 'account', path: ['Car', 'Car loan'] },
      from: 'asset',
      to: 'liability',
    })
    expect(adjustmentLine(moved, plain)).toBe(
      'Car › Car loan: Moved to the top level, because it was under an account of another type.',
    )
    expect(adjustmentLine(moved, expert)).toBe(
      "Car › Car loan: Moved to the top level: an account of class Liability can't be under one of class Asset.",
    )
    const security = anAdjustment({
      kind: 'symbol_changed',
      item: { type: 'security', namespace: 'NASDAQ', symbol: 'ACME' },
      from: 'acme',
      to: 'ACME',
    })
    expect(adjustmentLine(security, plain)).toMatch(/^ACME: /)
    expect(adjustmentLine(security, expert)).toMatch(/^NASDAQ:ACME: /)
  })

  it('FEAT-IMPORT-GNUCASH-AC19: an unbalanced transaction reads "off by" its difference', () => {
    // Intl puts a no-break space between the code and the number.
    expect(problemLine(AC19_PROBLEMS[0]!, context(false)).replaceAll('\u00a0', ' ')).toBe(
      "May 12, 2004 · Rent · Checking: Doesn't balance: off by EUR 0.50",
    )
  })

  it('FEAT-IMPORT-GNUCASH-AC18: unsupported currencies are named', () => {
    const p = aProblem({ kind: 'unsupported_currencies', item: { type: 'book' }, codes: ['DEM'] })
    expect(problemLine(p, context(false))).toBe(
      "This book uses currencies KuduCash doesn't support yet: DEM.",
    )
  })
})

// @vitest-environment node
import { describe, expect, it } from 'vitest'
import type { FormatContext } from '@/i18n/context'
import { createKuduCashI18n } from '@/i18n'
import type { PresentContext } from './present'
import { renderProblemList, renderReport } from './report'
import { AC19_PROBLEMS, aReport, anAdjustment } from './testing'

const format: FormatContext = {
  language: 'en',
  formats: 'en-US',
  dateFormat: 'region',
  firstDay: 'region',
  defaultCurrency: null,
}
function context(): PresentContext {
  const t = createKuduCashI18n('en').global.t as (k: string, p?: Record<string, string>) => string
  return { t: (k, p) => t(k, p ?? {}), format, expert: false }
}

describe('the saved texts (FEAT-IMPORT-GNUCASH 13)', () => {
  it('FEAT-IMPORT-GNUCASH-AC19: Save list contains all six problems, grouped by kind', () => {
    const text = renderProblemList('Household.gnucash', AC19_PROBLEMS, context()).replaceAll(
      '\u00a0',
      ' ',
    )
    const lines = text.split('\n')
    expect(lines[0]).toBe('Problems in Household.gnucash')
    expect(lines.filter((l) => l.startsWith('- '))).toHaveLength(6)
    expect(text).toContain("Transactions that don't balance (2)")
    expect(text.indexOf('off by EUR 0.50')).toBeLessThan(text.indexOf('off by EUR 10.00'))
  })

  it('the report lists counts, the balance check, every adjustment and what was left out', () => {
    const merged = Array.from({ length: 3 }, (_, i) =>
      anAdjustment({
        kind: 'prices_merged',
        item: {
          type: 'price',
          commodity: 'ACME',
          currency: 'EUR',
          date: `2024-01-0${String(i + 1)}`,
        },
        from: null,
        to: null,
      }),
    )
    const text = renderReport(
      aReport({
        imported_at: '2026-12-09T10:00:00Z',
        balances_checked: 87,
        adjustments: [anAdjustment(), ...merged],
        not_imported: [{ kind: 'scheduled', count: 2 }],
        split_action_as_number: true,
      }),
      context(),
    )
    expect(text).toContain('Import report for Household.gnucash')
    expect(text).toContain('Format: GnuCash XML (compressed)')
    expect(text).toContain('Transactions: 40')
    expect(text).toContain('All 87 account balances match GnuCash.')
    expect(text).toContain('Will be adjusted (4)')
    expect(text).toContain('Prices on the same day merged (3)')
    // The saved report lists the items of a counted adjustment.
    expect(text.split('\n').filter((l) => l.includes('Price of ACME'))).toHaveLength(3)
    expect(text).toContain('- Scheduled transactions: 2')
    expect(text).toContain('Action field for numbers')
  })
})

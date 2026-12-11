import Decimal from 'decimal.js'
import type { MockHandlers } from '@/api/mock'
import type {
  ImportSourceDto,
  LineRowDto,
  MatchDetailsDto,
  ReviewSummaryDto,
  StatementInfoDto,
  StatementOpenDto,
} from '@/api/generated/types'

/** Builders for the statement import's DTOs and mock handlers in tests. */

export function aSource(over: Partial<ImportSourceDto> = {}): ImportSourceDto {
  return { source: 's1', file_name: 'Kontoauszug.xml', format: 'camt053', ...over }
}

export function aSummary(over: Partial<ReviewSummaryDto> = {}): ReviewSummaryDto {
  return {
    lines: 12,
    new: 10,
    matches: 2,
    already_imported: 0,
    skipped: 0,
    problems: 0,
    ready: 0,
    suggested: 0,
    to_check: 0,
    money_in: '0.00',
    money_out: '0.00',
    skipped_zero: 0,
    skipped_pending: 0,
    closing: null,
    decisions: 0,
    ...over,
  }
}

export function anInfo(over: Partial<StatementInfoDto> = {}): StatementInfoDto {
  return {
    index: 0,
    account_ref: 'DE89370400440532013000',
    currency: 'EUR',
    period: ['2026-11-01', '2026-11-30'],
    lines: 12,
    ...over,
  }
}

export const review = (over: Partial<ReviewSummaryDto> = {}): StatementOpenDto => ({
  kind: 'review',
  summary: aSummary(over),
  csv: null,
})

/** Handlers for the operations a statement import starts with; override any of them. */
export function statementHandlers(over: MockHandlers = {}): MockHandlers {
  return {
    statement_source_from_path: () => aSource(),
    statement_open: () => review(),
    statement_progress: () => ({ phase: 'reading', done: 0, total: 0 }),
    cancel_statement: () => ({}),
    discard_statement_source: () => ({}),
    ...over,
  }
}

/** A review row of the fake core; `base` is what it is when not skipped. */
export type FakeLine = LineRowDto & {
  base: 'new' | 'match' | 'already_imported' | 'problem'
  match?: MatchDetailsDto
}

export function aLine(over: Partial<FakeLine> & { id: number }): FakeLine {
  const status = over.status ?? 'new'
  return {
    status,
    reason: null,
    reason_params: {},
    date: '2026-11-03',
    description: `Line ${String(over.id)}`,
    payment_text: '',
    number: null,
    bank_ref: null,
    amount: '-10.00',
    category: null,
    suggested: null,
    choice: null,
    score: null,
    ready: false,
    reconciled_match: false,
    base: status === 'skipped' ? 'new' : status,
    ...over,
  }
}

/**
 * A fake core for the review: the lines are kept here, and `statement_lines`,
 * `statement_set_category` and `statement_set_skipped` behave as the real ones do for
 * filters, counts and the ready count. `closing` computes the closing check.
 */
export function fakeStatement(
  initial: FakeLine[],
  opts: { closing?: (ready: FakeLine[]) => ReviewSummaryDto['closing'] } = {},
) {
  const rows = initial
  const isReady = (r: FakeLine) =>
    r.status === 'match' || (r.status === 'new' && r.category !== null && r.suggested !== 'check')
  const visible = (r: FakeLine, filter: string): boolean =>
    ({
      all: r.status !== 'already_imported',
      needs_category: r.status === 'new' && (r.category === null || r.suggested === 'check'),
      suggested: r.suggested !== null,
      matches: r.status === 'match',
      already_imported: r.status === 'already_imported',
      skipped: r.status === 'skipped',
      problems: r.status === 'problem',
    })[filter] ?? true
  const summary = (): ReviewSummaryDto => {
    const ready = rows.filter(isReady)
    const sum = (f: (a: Decimal) => boolean) =>
      ready
        .map((r) => new Decimal(r.amount ?? 0))
        .filter(f)
        .reduce((a, b) => a.plus(b), new Decimal(0))
    return aSummary({
      lines: rows.length,
      new: rows.filter((r) => r.status === 'new').length,
      matches: rows.filter((r) => r.status === 'match').length,
      already_imported: rows.filter((r) => r.status === 'already_imported').length,
      skipped: rows.filter((r) => r.status === 'skipped').length,
      problems: rows.filter((r) => r.status === 'problem').length,
      ready: ready.length,
      suggested: rows.filter((r) => r.status === 'new' && r.suggested !== null).length,
      to_check: rows.filter((r) => r.status === 'new' && r.suggested === 'check').length,
      money_in: sum((a) => a.isPositive()).toFixed(2),
      money_out: sum((a) => a.isNegative())
        .abs()
        .toFixed(2),
      closing: opts.closing?.(ready) ?? null,
      decisions: rows.filter(
        (r) =>
          r.status !== 'already_imported' &&
          r.status !== 'problem' &&
          (r.category !== null ||
            (r.choice !== null && r.choice !== 'keep_mine') ||
            r.status === 'skipped'),
      ).length,
    })
  }
  const counts = (text: string) => {
    const matching = rows.filter((r) =>
      `${r.description} ${r.payment_text}`.toLowerCase().includes(text),
    )
    const n = (f: string) => matching.filter((r) => visible(r, f)).length
    return {
      all: n('all'),
      needs_category: n('needs_category'),
      suggested: n('suggested'),
      matches: n('matches'),
      already_imported: n('already_imported'),
      skipped: n('skipped'),
      problems: n('problems'),
    }
  }
  const handlers: MockHandlers = {
    statement_lines: (r) => {
      const text = r.text.toLowerCase()
      const shown = rows.filter(
        (x) =>
          visible(x, r.filter) && `${x.description} ${x.payment_text}`.toLowerCase().includes(text),
      )
      return {
        total: shown.length,
        counts: counts(text),
        rows: shown
          .slice(r.offset, r.offset + r.limit)
          .map(({ base: _base, match: _match, ...row }) => ({
            ...row,
            ready: isReady(x(row.id)),
          })),
      }
    },
    statement_summary: () => summary(),
    statement_match: (r) => {
      const m = x(r.line).match
      if (!m) throw new Error('no match')
      return m
    },
    statement_set_choice: (r) => {
      const row = x(r.line)
      row.choice = r.choice
      if (r.split !== null && row.match) row.match = { ...row.match, chosen: r.split }
      if (r.choice === 'not_a_match') {
        row.status = 'new'
        row.score = null
      } else row.status = 'match'
      return summary()
    },
    statement_set_category: (r) => {
      for (const id of r.lines) {
        const row = x(id)
        if (row.status === 'new') {
          row.category = r.category
          row.suggested = null
        }
      }
      return summary()
    },
    statement_accept_suggestions: (r) => {
      for (const id of r.lines) x(id).suggested = null
      return summary()
    },
    statement_set_skipped: (r) => {
      for (const id of r.lines) {
        const row = x(id)
        if (r.skipped && (row.status === 'new' || row.status === 'match')) row.status = 'skipped'
        else if (!r.skipped && row.status === 'skipped') {
          row.status = row.base
          row.reason = null
        }
      }
      return summary()
    },
  }
  function x(id: number): FakeLine {
    const row = rows.find((l) => l.id === id)
    if (!row) throw new Error(`no line ${String(id)}`)
    return row
  }
  return { rows, handlers, summary }
}

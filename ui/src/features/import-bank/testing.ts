import type { MockHandlers } from '@/api/mock'
import type {
  ImportSourceDto,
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
    money_in: '0.00',
    money_out: '0.00',
    skipped_zero: 0,
    skipped_pending: 0,
    closing: null,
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

/** Shared fixtures of the history views' integration tests. */
import { KuduCashError } from '@/api/errors'
import type { ChangeViewDto, EntryHeaderDto, HistoryRowDto } from '@/api/generated/types'
import type { MockHandlers } from '@/api/mock'
import { EUR, openBookHandlers } from '@/test/shell'

/** An instant `minutes` before now, as the API sends it. */
export const ago = (minutes: number): string =>
  new Date(Date.now() - minutes * 60_000).toISOString().replace(/\.\d{3}Z$/, 'Z')

export function historyRow(seq: number, o: Partial<HistoryRowDto> = {}): HistoryRowDto {
  return {
    seq,
    recorded_at: ago(90),
    kind: 'command',
    command: 'create_transaction',
    origin: 'desktop',
    summary: { key: 'history.create_transaction', params: { description: `Row ${String(seq)}` } },
    target: null,
    change_count: 1,
    undone: false,
    has_details: false,
    ...o,
  }
}

export const creation = (seq = 1): HistoryRowDto =>
  historyRow(seq, {
    command: 'create_book',
    summary: { key: 'history.create_book', params: { name: 'Household' } },
  })

/** A book whose history is `rows` (newest first), paged by `before_seq` like the core. */
export function historyHandlers(
  rows: () => HistoryRowDto[],
  over: MockHandlers = {},
): MockHandlers {
  return openBookHandlers({
    history: (r) =>
      rows()
        .filter((row) => r.before_seq === null || row.seq < r.before_seq)
        .slice(0, r.limit),
    history_newer_count: (r) => rows().filter((row) => row.seq > r.after_seq).length,
    history_floor: () => null,
    last_reconciliation: () => null,
    ...over,
  })
}

/** A created transaction as a change, with its plain amounts. */
export function createdTransaction(
  id: string,
  description: string,
  o: { currency?: string; splits?: [string, string, string][]; derived?: string } = {},
): ChangeViewDto {
  const splits = o.splits ?? [
    ['groceries', '12.50', '12.50'],
    ['checking', '-12.50', '-12.50'],
  ]
  return {
    entity: { kind: 'transaction', id },
    before: null,
    after: {
      entity: 'transaction',
      state: {
        id,
        currency: o.currency ?? EUR,
        post_date: '2026-12-01',
        entered_at: '2026-12-01T09:00:00Z',
        number: null,
        description,
        notes: null,
        splits: splits.map(([account, value, amount], i) => ({
          id: `${id}-s${String(i)}`,
          account,
          value,
          amount,
          memo: '',
          action: null,
          reconcile: { kind: 'not_reconciled' },
          bank_ref: null,
        })),
        void: null,
      },
    },
    derived_from: null,
    before_shown: [],
    after_shown: splits.map(([, , amount], i) => ({ split: `${id}-s${String(i)}`, amount })),
  }
}

/** Handlers for one entry and its changes, paged like the core. */
export function entryHandlers(
  header: EntryHeaderDto,
  changes: ChangeViewDto[],
  over: MockHandlers = {},
): MockHandlers {
  return historyHandlers(() => [header.row], {
    history_entry: (r) => {
      if (r.seq !== header.row.seq) throw new KuduCashError('app.not_found')
      return header
    },
    history_entry_changes: (r) => {
      if (r.seq !== header.row.seq) throw new KuduCashError('app.not_found')
      if (r.limit > 100) throw new KuduCashError('app.page_size')
      return {
        total: changes.length,
        offset: r.offset,
        changes: changes.slice(r.offset, r.offset + r.limit),
        deleted: [],
      }
    },
    ...over,
  })
}

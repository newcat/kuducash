/** Shared fixtures of the history views' integration tests. */
import type { HistoryRowDto } from '@/api/generated/types'
import type { MockHandlers } from '@/api/mock'
import { openBookHandlers } from '@/test/shell'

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

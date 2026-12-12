import type {
  AccountDto,
  AggregateValuationDto,
  SearchResultRowDto,
  TextSegmentDto,
} from '@/api/generated/types'
import type { MessageKey } from '@/i18n/msg'
import { fullName, type Translate } from '@/features/register/present'

export type SearchColumn = 'date' | 'description' | 'from' | 'to' | 'other' | 'status' | 'amount'

/**
 * The columns of the results (FEAT-SEARCH 4.2, 4.4): From and To without an account filter; with
 * one, the register's other side, the status icon (accounts only) and the account's amount.
 */
export function searchColumns(o: { filtered: boolean; category: boolean }): SearchColumn[] {
  if (!o.filtered) return ['date', 'description', 'from', 'to', 'amount']
  return o.category
    ? ['date', 'description', 'other', 'amount']
    : ['date', 'description', 'other', 'status', 'amount']
}

/** The columns a header can sort by (FEAT-SEARCH 4.6). */
export const SORTABLE: readonly SearchColumn[] = ['date', 'description', 'amount']

/** What a From, To or other-side cell shows for its accounts. */
export interface SideCell {
  text: string
  /** Every name, for the tooltip and the screen-reader text of "Several (n)". */
  list: string[] | null
}

/** The names of `ids`: own names in plain mode, full paths in expert mode (4.2). */
export function sideNames(
  ids: readonly string[],
  accounts: ReadonlyMap<string, AccountDto>,
  expert: boolean,
): string[] {
  return ids.flatMap((id) => {
    const a = accounts.get(id)
    if (!a) return []
    return [expert ? fullName(a, accounts) : a.name]
  })
}

/** One account by name, several as "Several (3)" with the full list (FEAT-SEARCH 4.2). */
export function sideCell(names: readonly string[], t: Translate): SideCell {
  if (names.length === 0) return { text: '', list: null }
  if (names.length === 1) return { text: names[0] as string, list: null }
  return { text: t('search.several', { count: names.length }), list: [...names] }
}

/** What a screen reader hears for a side cell: the text, then the full list. */
export function sideSpeech(cell: SideCell): string {
  return cell.list === null ? cell.text : `${cell.text}: ${cell.list.join(', ')}`
}

/**
 * The other side of a row for an account filter (4.4): every account of the transaction outside
 * the filter's scope, in From then To order, without repeats. Empty when it stays within.
 */
export function otherSide(row: SearchResultRowDto, scope: ReadonlySet<string>): string[] {
  return [...new Set([...row.from, ...row.to].filter((id) => !scope.has(id)))]
}

/**
 * The accounts "Go to other account…" offers (4.8): those the transaction touches, apart from the
 * one Open in register already opens.
 */
export function otherAccounts(row: SearchResultRowDto): string[] {
  return [...new Set([...row.from, ...row.to])].filter((id) => id !== row.open_account)
}

/** The register that Open in register shows, with the transaction selected (4.7). */
export const openPath = (row: SearchResultRowDto, account: string = row.open_account): string =>
  `/accounts/${account}/transactions/${row.transaction}`

/** The text of a result's segments, e.g. for a row's accessible name. */
export const segmentsText = (segments: readonly { text: string }[]): string =>
  segments.map((s) => s.text).join('')

/** The direction word after an account total: "Total: €412.80 spent" (FEAT-SEARCH 5.2). */
export function totalDirection(a: AccountDto | undefined, negative: boolean): MessageKey | null {
  if (a?.class === 'expense')
    return negative ? 'register.direction.refund' : 'register.direction.spent'
  if (a?.class === 'income')
    return negative ? 'register.direction.returned' : 'register.direction.received'
  return null
}

/** Whether an aggregate leaves something out, or uses an old price (5.5). */
export type TotalMarker = 'incomplete' | 'stale' | null
export function totalMarker(v: AggregateValuationDto): TotalMarker {
  if (v.status === 'missing') return 'incomplete'
  if (v.status === 'stale') return 'stale'
  return null
}

/**
 * What a result shows of the transaction's notes (FEAT-SEARCH 4.2, as the register's FEAT-REGISTER
 * 3.1): the first non-blank line, trimmed, with the core's marks kept; whether more text follows;
 * and the full text for the tooltip and screen readers. `null` when there are no notes or only
 * blanks.
 */
export function notesPreview(
  notes: readonly TextSegmentDto[] | null,
): { first: TextSegmentDto[]; more: boolean; text: string } | null {
  if (notes === null) return null
  // Split the segments into lines, keeping each piece's mark.
  let current: TextSegmentDto[] = []
  const lines: TextSegmentDto[][] = [current]
  for (const s of notes) {
    s.text.split('\n').forEach((piece, i) => {
      if (i > 0) lines.push((current = []))
      if (piece !== '') current.push({ text: piece, marked: s.marked })
    })
  }
  const plain = (line: readonly TextSegmentDto[]) => line.map((s) => s.text).join('')
  const filled = lines.filter((l) => plain(l).trim() !== '')
  const line = filled[0]
  if (line === undefined) return null
  // Trim the line as a whole, then cut the segments to the kept range.
  const whole = plain(line)
  const start = whole.length - whole.trimStart().length
  const end = whole.trimEnd().length
  const first: TextSegmentDto[] = []
  let at = 0
  for (const s of line) {
    const from = Math.max(start, at)
    const to = Math.min(end, at + s.text.length)
    if (from < to) first.push({ text: s.text.slice(from - at, to - at), marked: s.marked })
    at += s.text.length
  }
  return { first, more: filled.length > 1, text: plain(notes) }
}

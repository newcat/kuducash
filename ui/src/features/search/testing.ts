/** Shared fixtures of the search view's integration tests. */
import type {
  AggregateValuationDto,
  SearchCriteriaDto,
  SearchResultRowDto,
  SearchTotalDto,
  TextSegmentDto,
} from '@/api/generated/types'
import type { MockHandlers } from '@/api/mock'
import { EUR, openBookHandlers } from '@/test/shell'

export const seg = (text: string, marked = false): TextSegmentDto => ({ text, marked })

/** A result row; a transfer-free expense from Checking to Groceries unless `o` says otherwise. */
export function resultRow(
  id: string,
  description: string,
  o: Partial<SearchResultRowDto> = {},
): SearchResultRowDto {
  return {
    transaction: id,
    post_date: '2026-06-01',
    number: null,
    description: [seg(description)],
    notes: null,
    matched_line: null,
    from: ['checking'],
    to: ['groceries'],
    amount: { amount: '42.50', commodity: EUR },
    account_amounts: [{ amount: '-42.50', commodity: EUR }],
    status: null,
    voided: false,
    upcoming: false,
    open_account: 'checking',
    ...o,
  }
}

export const eur = (
  amount: string,
  status: AggregateValuationDto['status'] = 'exact',
): AggregateValuationDto => ({
  status,
  known: { amount, commodity: EUR },
  unconverted: [],
  prices_used: [],
})

export const flows = (spent: string, received = '0.00'): SearchTotalDto => ({
  kind: 'flows',
  spent: eur(spent),
  received: eur(received),
})

const fold = (s: string) => s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase()
/** Fixture amounts have at most 6 integer digits: padding makes strings sort as numbers. */
const pad = (amount: string) => amount.padStart(12, '0')
const plain = (segments: readonly TextSegmentDto[]) => segments.map((s) => s.text).join('')

/** What the core would answer for the words of `criteria`, in the order asked (fixtures only). */
export function matching(
  rows: readonly SearchResultRowDto[],
  c: SearchCriteriaDto,
): SearchResultRowDto[] {
  const words = c.terms.map((t) => fold(t.text))
  const found = rows.filter((r) =>
    words.every((w) =>
      fold(
        plain(r.description) + ' ' + plain(r.notes ?? []) + ' ' + plain(r.matched_line ?? []),
      ).includes(w),
    ),
  )
  const key = c.sort.key
  const value = (r: SearchResultRowDto) =>
    key === 'date' ? r.post_date : key === 'amount' ? pad(r.amount.amount) : plain(r.description)
  const sorted = [...found].sort((a, b) => (value(a) < value(b) ? -1 : value(a) > value(b) ? 1 : 0))
  return c.sort.descending ? sorted.reverse() : sorted
}

/** A book whose transactions are `rows`, paged like the core. */
export function searchHandlers(
  rows: () => SearchResultRowDto[],
  o: { total?: () => SearchTotalDto } & MockHandlers = {},
): MockHandlers {
  const { total, ...over } = o
  return openBookHandlers({
    search_page: (r) => {
      const found = matching(rows(), r.criteria)
      return {
        total: found.length,
        offset: r.offset,
        rows: found.slice(r.offset, r.offset + r.limit),
      }
    },
    search_total: () => total?.() ?? flows('0.00'),
    ...over,
  })
}

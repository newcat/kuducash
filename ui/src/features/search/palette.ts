import { useQuery } from '@tanstack/vue-query'
import { computed, onBeforeUnmount, ref, watch, type Ref } from 'vue'
import { useClient } from '@/api'
import type { SearchCriteriaDto, SearchResultRowDto } from '@/api/generated/types'
import { localToday } from '@/api/queries'
import { useFormat } from '@/i18n/context'
import { debounce } from '@/lib/debounce'
import { searchTerms } from '@/lib/search-terms'

/** Results the palette's group shows (FEAT-SEARCH 7.1). */
export const PALETTE_ROWS = 5
/** Typing reaches the query after a 100 ms pause (NFR-PERFORMANCE 3.4). */
const DEBOUNCE_MS = 100
/** Without a prefix the group appears from this many characters (FEAT-SEARCH 7.4). */
const MIN_CHARS = 2

/**
 * The palette's Transactions group (FEAT-SEARCH 7): the first 5 transactions whose text matches
 * the query, newest first, without close matches (AC25) and without any other criteria. `prefix`
 * is the palette's prefix character. Each query text has its own cache entry, so a response that
 * arrives after the text changed never replaces the current results (7.5).
 */
export function useTransactionsGroup(query: Ref<string>, prefix: Ref<string | null>) {
  const client = useClient()
  const ctx = useFormat()
  const today = localToday()

  // The group shows for `#` with any text, or without a prefix from two characters.
  const wanted = computed(() => {
    const text = query.value.trim()
    if (prefix.value === '#') return text.length > 0
    return prefix.value === null && Array.from(text).length >= MIN_CHARS
  })
  const settled = ref('')
  const send = debounce((text: string) => {
    settled.value = text
  }, DEBOUNCE_MS)
  watch(
    () => (wanted.value ? query.value.trim() : ''),
    (text) => {
      if (text === '') {
        send.cancel()
        settled.value = ''
      } else send(text)
    },
    { immediate: true },
  )
  onBeforeUnmount(() => {
    send.cancel()
  })

  const criteria = computed<SearchCriteriaDto | null>(() => {
    if (settled.value === '') return null
    return {
      terms: searchTerms(settled.value, ctx.value.formats),
      close_matches: false,
      from: null,
      to: null,
      account: null,
      amount_from: null,
      amount_to: null,
      status: null,
      sort: { key: 'date', descending: true },
      language: ctx.value.language,
      sign: 'plain',
    }
  })
  const result = useQuery({
    queryKey: computed(() => ['palette_transactions', criteria.value, today] as const),
    enabled: computed(() => criteria.value !== null && criteria.value.terms.length > 0),
    queryFn: () =>
      client.call('search_page', {
        criteria: criteria.value as SearchCriteriaDto,
        today,
        offset: 0,
        limit: PALETTE_ROWS,
      }),
  })
  const rows = computed<SearchResultRowDto[]>(() =>
    wanted.value && settled.value === query.value.trim() ? (result.data.value?.rows ?? []) : [],
  )
  return {
    /** The group is part of the palette for this query. */
    wanted,
    rows,
    /** The text "Search all transactions" opens search with. */
    text: computed(() => query.value.trim()),
  }
}

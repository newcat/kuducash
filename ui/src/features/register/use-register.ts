import { useQueries, useQuery, type UseQueryReturnType } from '@tanstack/vue-query'
import { computed, ref, watch, type Ref } from 'vue'
import { useClient } from '@/api/index'
import type { KuduCashError } from '@/api/errors'
import type {
  DateText,
  RegisterEntryDto,
  RegisterPageDto,
  RegisterQueryDto,
  RegisterScopeDto,
  RegisterSummaryDto,
  SignModeDto,
} from '@/api/generated/types'
import { localToday, queryKeys } from '@/api/queries'

/** Rows per register request: a few screens, well under the 500 cap. */
export const REGISTER_PAGE = 200
/** Pages kept in memory; the least recently used go first. */
const MAX_PAGES = 8

/**
 * A register as a sparse list (FEAT-REGISTER 11.1): `rows` has one slot per matching row,
 * `null` until its page arrives. Only the pages around the visible range are fetched.
 */
export function useRegister(query: Ref<RegisterQueryDto>) {
  const client = useClient()
  /** Page offsets, most recently used last. */
  const pages = ref<number[]>([0])
  const known = ref<{ total: number; matched: number } | null>(null)
  /**
   * The rows of the previous query, shown until the new query's first page arrives, so a
   * change of filter, order or scope doesn't blank the table (it would lose the user's place).
   */
  const previous = ref<{
    known: { total: number; matched: number }
    rows: readonly (RegisterEntryDto | null)[]
  } | null>(null)
  /** Counts queries whose first rows have arrived after a change; the view relocates on it. */
  const generation = ref(0)

  watch(
    () => JSON.stringify(query.value),
    () => {
      if (known.value !== null) previous.value = { known: known.value, rows: fresh.value }
      pages.value = [0]
      known.value = null
    },
  )

  function setRange(start: number, end: number): void {
    const last = known.value === null ? Infinity : Math.max(known.value.matched - 1, 0)
    const from = Math.max(start - REGISTER_PAGE, 0)
    const to = Math.min(end + REGISTER_PAGE, last)
    const wanted: number[] = []
    for (
      let offset = Math.floor(from / REGISTER_PAGE) * REGISTER_PAGE;
      offset <= to;
      offset += REGISTER_PAGE
    ) {
      wanted.push(offset)
    }
    const kept = pages.value.filter((p) => !wanted.includes(p))
    pages.value = [...kept, ...wanted].slice(-MAX_PAGES)
  }

  const results = useQueries({
    queries: computed(() =>
      pages.value.map((offset) => ({
        queryKey: [...queryKeys.register(query.value), offset] as const,
        queryFn: () =>
          client.call(
            'register_page',
            { query: query.value, offset, limit: REGISTER_PAGE },
            { background: true },
          ),
      })),
    ),
  })

  watch(
    results,
    (list) => {
      let newest: { at: number; page: RegisterPageDto } | null = null
      for (const r of list) {
        if (r.data && (newest === null || r.dataUpdatedAt > newest.at)) {
          newest = { at: r.dataUpdatedAt, page: r.data }
        }
      }
      if (newest) {
        const reset = known.value === null && previous.value !== null
        known.value = { total: newest.page.total, matched: newest.page.matched }
        previous.value = null
        if (reset) generation.value += 1
      }
    },
    { immediate: true },
  )

  const fresh = computed<readonly (RegisterEntryDto | null)[]>(() => {
    const out: (RegisterEntryDto | null)[] = new Array<RegisterEntryDto | null>(
      known.value?.matched ?? 0,
    ).fill(null)
    for (const r of results.value) {
      const page = r.data
      if (!page) continue
      page.rows.forEach((row, i) => {
        if (page.offset + i < out.length) out[page.offset + i] = row
      })
    }
    return out
  })

  const rows = computed(() =>
    known.value === null && previous.value !== null ? previous.value.rows : fresh.value,
  )
  const counts = computed(() => known.value ?? previous.value?.known ?? null)

  return {
    rows,
    total: computed(() => counts.value?.total ?? 0),
    matched: computed(() => counts.value?.matched ?? 0),
    isPending: computed(() => counts.value === null && !results.value.some((r) => r.isError)),
    generation,
    isError: computed(() => results.value.some((r) => r.isError)),
    refetch: () => Promise.all(results.value.map((r) => r.refetch())),
    setRange,
    positionOf: async (transaction: string): Promise<number | null> =>
      await client.call('register_position_of', { query: query.value, transaction }),
    positionOfDate: async (date: DateText): Promise<number> =>
      await client.call('register_go_to_date', { query: query.value, date }),
  }
}

/** The summary strip (FEAT-REGISTER 1.3), as of the device's today. */
export function useRegisterSummary(
  scope: Ref<RegisterScopeDto>,
  sign: Ref<SignModeDto>,
): UseQueryReturnType<RegisterSummaryDto, KuduCashError> {
  const client = useClient()
  return useQuery({
    queryKey: computed(() => queryKeys.registerSummary(scope.value, sign.value, localToday())),
    queryFn: () =>
      client.call(
        'register_summary',
        { scope: scope.value, sign: sign.value, today: localToday() },
        { background: true },
      ),
  })
}

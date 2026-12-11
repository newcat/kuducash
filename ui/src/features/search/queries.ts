import {
  keepPreviousData,
  useInfiniteQuery,
  useQuery,
  type UseQueryReturnType,
} from '@tanstack/vue-query'
import { computed, onBeforeUnmount, ref, watch, type Ref } from 'vue'
import { useClient } from '@/api'
import type { OcashError } from '@/api/errors'
import type {
  DateText,
  SearchCriteriaDto,
  SearchPageDto,
  SearchResultRowDto,
  SearchTotalDto,
} from '@/api/generated/types'
import { PENDING_AFTER_MS } from '@/design-system/components/pending'

/** Rows per request; the core allows at most 500 (FEAT-SEARCH 8.1). */
export const SEARCH_PAGE = 100

export const searchKeys = {
  page: (c: SearchCriteriaDto | null, today: DateText) => ['search_page', c, today] as const,
  total: (c: SearchCriteriaDto | null, today: DateText) => ['search_total', c, today] as const,
}

/**
 * The results of `criteria` in pages of 100. Each criteria has its own cache entry, so a response
 * that arrives after the criteria changed fills its own entry and never replaces what the newer
 * criteria show (FEAT-SEARCH-AC16). While the new criteria load, the old rows stay.
 */
export function useSearchPages(criteria: Ref<SearchCriteriaDto | null>, today: DateText) {
  const client = useClient()
  const query = useInfiniteQuery<
    SearchPageDto,
    OcashError,
    { pages: SearchPageDto[] },
    readonly unknown[],
    number
  >({
    queryKey: computed(() => searchKeys.page(criteria.value, today)),
    enabled: computed(() => criteria.value !== null),
    queryFn: ({ pageParam }) =>
      client.call('search_page', {
        criteria: criteria.value as SearchCriteriaDto,
        today,
        offset: pageParam,
        limit: SEARCH_PAGE,
      }),
    initialPageParam: 0,
    getNextPageParam: (last) => {
      const next = last.offset + last.rows.length
      return next < last.total && last.rows.length > 0 ? next : undefined
    },
    placeholderData: keepPreviousData,
  })
  const pages = computed(() => query.data.value?.pages ?? [])
  const rows = computed<SearchResultRowDto[]>(() => pages.value.flatMap((p) => p.rows))
  return {
    rows,
    /** The number of matching transactions, over all pages. */
    total: computed(() => pages.value[0]?.total ?? null),
    hasMore: computed(() => query.hasNextPage.value),
    loadMore(): void {
      if (query.hasNextPage.value && !query.isFetchingNextPage.value) void query.fetchNextPage()
    },
    /** No rows yet for any criteria. */
    isPending: computed(() => query.isPending.value && !query.isError.value),
    /** A request is on its way (the rows shown may be the previous criteria's). */
    isFetching: computed(() => query.isFetching.value),
    isError: computed(() => query.isError.value),
    retry: () => query.refetch(),
  }
}

/** The total over all results (FEAT-SEARCH 5); the core computes it. */
export function useSearchTotal(
  criteria: Ref<SearchCriteriaDto | null>,
  today: DateText,
): UseQueryReturnType<SearchTotalDto, OcashError> {
  const client = useClient()
  return useQuery<SearchTotalDto, OcashError>({
    queryKey: computed(() => searchKeys.total(criteria.value, today)),
    enabled: computed(() => criteria.value !== null),
    queryFn: () =>
      client.call('search_total', { criteria: criteria.value as SearchCriteriaDto, today }),
    placeholderData: keepPreviousData,
  })
}

/** `flag` once it has been set for 300 ms: the pending indicators of UX-PRINCIPLES P6. */
export function useDelayedFlag(flag: Ref<boolean>, ms: number = PENDING_AFTER_MS): Ref<boolean> {
  const shown = ref(false)
  let timer: ReturnType<typeof setTimeout> | null = null
  const stop = () => {
    if (timer !== null) clearTimeout(timer)
    timer = null
  }
  watch(
    flag,
    (on) => {
      stop()
      if (!on) {
        shown.value = false
        return
      }
      timer = setTimeout(() => {
        shown.value = true
      }, ms)
    },
    { immediate: true },
  )
  onBeforeUnmount(stop)
  return shown
}

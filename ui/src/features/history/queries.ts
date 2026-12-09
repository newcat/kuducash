import { useInfiniteQuery, useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, onBeforeUnmount, onMounted, ref, type Ref } from 'vue'
import { useClient } from '@/api'
import type { OcashError } from '@/api/errors'
import type {
  HistoryFilterDto,
  HistoryFloorDto,
  HistoryRowDto,
  ReconciliationPointDto,
} from '@/api/generated/types'

/** Keyset pages of the book-wide list (plan decision 8). */
export const HISTORY_PAGE = 100

export const historyKeys = {
  list: (f: HistoryFilterDto) => ['history', f] as const,
  floor: ['history_floor'] as const,
  lastReconciliation: (account: string) => ['last_reconciliation', account] as const,
}

/**
 * The book-wide history in pages, newest first, and the count of newer entries since the
 * list was loaded (FEAT-HISTORY 3.5, 3.6). The list itself doesn't refetch on focus, so it
 * never moves under the pointer; `showNewer` reloads it from the top.
 */
export function useHistoryPages(filter: Ref<HistoryFilterDto>) {
  const client = useClient()
  const queryClient = useQueryClient()
  const query = useInfiniteQuery<
    HistoryRowDto[],
    OcashError,
    { pages: HistoryRowDto[][] },
    readonly unknown[],
    number | null
  >({
    queryKey: computed(() => historyKeys.list(filter.value)),
    queryFn: ({ pageParam }) =>
      client.call('history', { before_seq: pageParam, limit: HISTORY_PAGE, filter: filter.value }),
    initialPageParam: null,
    getNextPageParam: (last) =>
      last.length === HISTORY_PAGE ? (last.at(-1)?.seq ?? undefined) : undefined,
  })
  const rows = computed(() => query.data.value?.pages.flat() ?? [])
  const newer = ref(0)

  async function checkNewer(): Promise<void> {
    const top = rows.value[0]
    if (!top) return
    try {
      newer.value = await client.call(
        'history_newer_count',
        { after_seq: top.seq, filter: filter.value },
        { background: true },
      )
    } catch {
      // Freshness is a hint; the list stays as it is.
    }
  }
  async function showNewer(): Promise<void> {
    newer.value = 0
    await queryClient.resetQueries({ queryKey: historyKeys.list(filter.value) })
  }
  function loadMore(): void {
    if (query.hasNextPage.value && !query.isFetchingNextPage.value) void query.fetchNextPage()
  }
  const onFocus = () => void checkNewer()
  onMounted(() => {
    window.addEventListener('focus', onFocus)
    // Back to a cached list: entries may have been added meanwhile.
    if (rows.value.length > 0) void checkNewer()
  })
  onBeforeUnmount(() => {
    window.removeEventListener('focus', onFocus)
  })
  return {
    rows,
    hasMore: computed(() => query.hasNextPage.value),
    loadMore,
    newer,
    showNewer,
    isPending: computed(() => query.isPending.value),
    isError: computed(() => query.isError.value),
    retry: () => query.refetch(),
  }
}

export function useHistoryFloor() {
  const client = useClient()
  return useQuery<HistoryFloorDto | null, OcashError>({
    queryKey: historyKeys.floor,
    queryFn: () => client.call('history_floor', {}),
  })
}

export function useLastReconciliation(account: Ref<string | null>) {
  const client = useClient()
  return useQuery<ReconciliationPointDto | null, OcashError>({
    queryKey: computed(() => historyKeys.lastReconciliation(account.value ?? '')),
    queryFn: () => client.call('last_reconciliation', { account: account.value ?? '' }),
    enabled: computed(() => account.value !== null),
  })
}

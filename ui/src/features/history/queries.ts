import { useInfiniteQuery, useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, onBeforeUnmount, onMounted, ref, type Ref } from 'vue'
import { useClient } from '@/api'
import type { KuduCashError } from '@/api/errors'
import type {
  ChangePageDto,
  EntityRefDto,
  EntryHeaderDto,
  HistoryFilterDto,
  HistoryFloorDto,
  HistoryRowDto,
  ItemHistoryDto,
  ReconciliationPointDto,
  SignModeDto,
} from '@/api/generated/types'

/** Keyset pages of the book-wide list (plan decision 8). */
export const HISTORY_PAGE = 100

export const historyKeys = {
  list: (f: HistoryFilterDto) => ['history', f] as const,
  floor: ['history_floor'] as const,
  lastReconciliation: (account: string) => ['last_reconciliation', account] as const,
  entry: (seq: number) => ['history_entry', seq] as const,
  changes: (seq: number, sign: SignModeDto) => ['history_entry_changes', seq, sign] as const,
  item: (entity: EntityRefDto, sign: SignModeDto) => ['history_item', entity, sign] as const,
}

/** An item's entries per request (FEAT-HISTORY 5). */
export const ITEM_PAGE = 100

/** The most changes one request asks for (FEAT-HISTORY 4.4). */
export const CHANGES_PAGE = 100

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
    KuduCashError,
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
    // A newer entry may be a shortening in another tab: its floor comes with it.
    await Promise.all([
      queryClient.resetQueries({ queryKey: historyKeys.list(filter.value) }),
      queryClient.invalidateQueries({ queryKey: historyKeys.floor }),
    ])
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
  return useQuery<HistoryFloorDto | null, KuduCashError>({
    queryKey: historyKeys.floor,
    queryFn: () => client.call('history_floor', {}),
  })
}

export function useLastReconciliation(account: Ref<string | null>) {
  const client = useClient()
  return useQuery<ReconciliationPointDto | null, KuduCashError>({
    queryKey: computed(() => historyKeys.lastReconciliation(account.value ?? '')),
    queryFn: () => client.call('last_reconciliation', { account: account.value ?? '' }),
    enabled: computed(() => account.value !== null),
  })
}

export function useHistoryEntry(seq: Ref<number>) {
  const client = useClient()
  return useQuery<EntryHeaderDto, KuduCashError>({
    queryKey: computed(() => historyKeys.entry(seq.value)),
    queryFn: () => client.call('history_entry', { seq: seq.value }),
  })
}

/** One entry's changes in pages of at most 100, in the order recorded. */
export function useEntryChanges(seq: Ref<number>, sign: Ref<SignModeDto>) {
  const client = useClient()
  const query = useInfiniteQuery<
    ChangePageDto,
    KuduCashError,
    { pages: ChangePageDto[] },
    readonly unknown[],
    number
  >({
    queryKey: computed(() => historyKeys.changes(seq.value, sign.value)),
    queryFn: ({ pageParam }) =>
      client.call('history_entry_changes', {
        seq: seq.value,
        offset: pageParam,
        limit: CHANGES_PAGE,
        sign: sign.value,
      }),
    initialPageParam: 0,
    getNextPageParam: (last) => {
      const next = last.offset + last.changes.length
      return next < last.total && last.changes.length > 0 ? next : undefined
    },
  })
  const pages = computed(() => query.data.value?.pages ?? [])
  return {
    changes: computed(() => pages.value.flatMap((p) => p.changes)),
    deleted: computed(() => pages.value.flatMap((p) => p.deleted)),
    hasMore: computed(() => query.hasNextPage.value),
    loadMore(): void {
      if (query.hasNextPage.value && !query.isFetchingNextPage.value) void query.fetchNextPage()
    },
    isPending: computed(() => query.isPending.value),
    isError: computed(() => query.isError.value),
    retry: () => query.refetch(),
  }
}

/** One item's history, newest first, in pages of 100 by `before_seq`. */
export function useItemHistory(entity: Ref<EntityRefDto>, sign: Ref<SignModeDto>) {
  const client = useClient()
  const query = useInfiniteQuery<
    ItemHistoryDto,
    KuduCashError,
    { pages: ItemHistoryDto[] },
    readonly unknown[],
    number | null
  >({
    queryKey: computed(() => historyKeys.item(entity.value, sign.value)),
    queryFn: ({ pageParam }) =>
      client.call('history_item', {
        entity: entity.value,
        before_seq: pageParam,
        limit: ITEM_PAGE,
        sign: sign.value,
      }),
    initialPageParam: null,
    getNextPageParam: (last) =>
      last.more ? (last.entries.at(-1)?.row.seq ?? undefined) : undefined,
  })
  const pages = computed(() => query.data.value?.pages ?? [])
  return {
    first: computed(() => pages.value[0] ?? null),
    entries: computed(() => pages.value.flatMap((p) => p.entries)),
    deleted: computed(() => pages.value.flatMap((p) => p.deleted)),
    /** The loaded entries reach the item's creation. */
    complete: computed(() => pages.value.at(-1)?.complete ?? false),
    hasMore: computed(() => query.hasNextPage.value),
    loadMore(): void {
      if (query.hasNextPage.value && !query.isFetchingNextPage.value) void query.fetchNextPage()
    },
    isPending: computed(() => query.isPending.value),
    isError: computed(() => query.isError.value),
    error: computed(() => query.error.value),
    retry: () => query.refetch(),
  }
}

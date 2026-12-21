import { useInfiniteQuery, useQueries, useQuery } from '@tanstack/vue-query'
import { computed, ref, watch, type Ref } from 'vue'
import { useClient } from '@/api'
import type { KuduCashError } from '@/api/errors'
import type {
  PriceListPageDto,
  PriceListRowDto,
  PriceLookupDto,
  PriceUpdatePageDto,
  PriceUpdateRowDto,
} from '@/api/generated/types'

/** Query keys of the prices views (FEAT-PRICES). */
export const pricesKeys = {
  all: ['prices'] as const,
  update: (date: string, showAll: boolean) => ['prices', 'update', date, showAll] as const,
  list: (commodity: string, userOnly: boolean) => ['prices', 'list', commodity, userOnly] as const,
  row: (commodity: string, date: string) => ['prices', 'row', commodity, date] as const,
}

/** Update rows per request: well under the 500 cap (NFR-PERFORMANCE 3.1). */
export const UPDATE_PAGE = 100

/** The Update prices rows, a page at a time (FEAT-PRICES 3.11). */
export function useUpdateRows(date: Ref<string>, showAll: Ref<boolean>) {
  const client = useClient()
  return useInfiniteQuery<
    PriceUpdatePageDto,
    KuduCashError,
    { pages: PriceUpdatePageDto[] },
    readonly unknown[],
    number
  >({
    queryKey: computed(() => pricesKeys.update(date.value, showAll.value)),
    queryFn: ({ pageParam }) =>
      client.call('price_update_page', {
        date: date.value,
        show_all: showAll.value,
        offset: pageParam,
        limit: UPDATE_PAGE,
      }),
    initialPageParam: 0,
    getNextPageParam: (last, all) => {
      const loaded = all.reduce((n, p) => n + p.rows.length, 0)
      return loaded < last.total ? loaded : undefined
    },
    retry: false,
  })
}

/** Price-list rows per request: a few screens, well under the 500 cap (NFR-PERFORMANCE 3.1). */
export const LIST_PAGE = 100
/** Pages kept in memory; the least recently used go first. */
const MAX_PAGES = 8

/**
 * The price list as a sparse list (FEAT-PRICES 4.5): one slot per price, `null` until its page
 * arrives. The view reports which rows it shows and the nearby pages load.
 */
export function usePriceListPages(commodity: Ref<string>, userOnly: Ref<boolean>) {
  const client = useClient()
  const pages = ref<number[]>([0])
  const total = ref<number | null>(null)
  /** The commodity's online price setting, as the newest page reports it. */
  const lookup = ref<PriceLookupDto | null>(null)
  watch([commodity, userOnly], () => {
    pages.value = [0]
    total.value = null
  })
  watch(commodity, () => {
    lookup.value = null
  })

  function setRange(start: number, end: number): void {
    const last = total.value === null ? Infinity : Math.max(total.value - 1, 0)
    const from = Math.max(start - LIST_PAGE, 0)
    const to = Math.min(end + LIST_PAGE, last)
    const wanted: number[] = []
    for (let offset = Math.floor(from / LIST_PAGE) * LIST_PAGE; offset <= to; offset += LIST_PAGE)
      wanted.push(offset)
    const kept = pages.value.filter((p) => !wanted.includes(p))
    pages.value = [...kept, ...wanted].slice(-MAX_PAGES)
  }

  const results = useQueries({
    queries: computed(() =>
      pages.value.map((offset) => ({
        queryKey: [...pricesKeys.list(commodity.value, userOnly.value), offset] as const,
        queryFn: () =>
          client.call('price_list', {
            commodity: commodity.value,
            user_only: userOnly.value,
            offset,
            limit: LIST_PAGE,
          }),
        retry: false,
      })),
    ),
  })
  watch(
    results,
    (list) => {
      let newest: { at: number; page: PriceListPageDto } | null = null
      for (const r of list)
        if (r.data && (newest === null || r.dataUpdatedAt > newest.at))
          newest = { at: r.dataUpdatedAt, page: r.data }
      if (newest) {
        total.value = newest.page.total
        // An older core's page has none; the section then stays out.
        lookup.value = (newest.page as { lookup?: PriceLookupDto }).lookup ?? null
      }
    },
    { immediate: true },
  )
  const rows = computed<readonly (PriceListRowDto | null)[]>(() => {
    const out = new Array<PriceListRowDto | null>(total.value ?? 0).fill(null)
    for (const r of results.value) {
      const page = r.data
      if (!page) continue
      page.rows.forEach((row, i) => {
        if (page.offset + i < out.length) out[page.offset + i] = row
      })
    }
    return out
  })
  return {
    rows,
    total: computed(() => total.value ?? 0),
    lookup,
    isPending: computed(() => total.value === null && !results.value.some((r) => r.isError)),
    isError: computed(() => results.value.some((r) => r.isError)),
    error: computed(() => results.value.find((r) => r.error)?.error ?? null),
    refetch: () => Promise.all(results.value.map((r) => r.refetch())),
    setRange,
  }
}

/** The summary line of a price list (FEAT-PRICES 4.2). */
export function usePriceRow(commodity: Ref<string>, date: Ref<string>) {
  const client = useClient()
  return useQuery<PriceUpdateRowDto, KuduCashError>({
    queryKey: computed(() => pricesKeys.row(commodity.value, date.value)),
    queryFn: () =>
      client.call('price_update_row', { commodity: commodity.value, date: date.value }),
    retry: false,
  })
}

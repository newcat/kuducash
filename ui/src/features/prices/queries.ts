import { useInfiniteQuery } from '@tanstack/vue-query'
import { computed, type Ref } from 'vue'
import { useClient } from '@/api'
import type { OcashError } from '@/api/errors'
import type { PriceUpdatePageDto } from '@/api/generated/types'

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
    OcashError,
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

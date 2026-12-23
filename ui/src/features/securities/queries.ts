import { useQuery } from '@tanstack/vue-query'
import { computed, type Ref } from 'vue'
import { useClient } from '@/api'
import type { KuduCashError } from '@/api/errors'
import type { SecurityRowDto, SecurityUsageDto } from '@/api/generated/types'
import { allPages, localToday, PAGE } from '@/api/queries'
import { pricesKeys } from '@/features/prices/queries'
import { usePrefsStore } from '@/stores/prefs'

export interface Securities {
  /** Held ones among `rows`; they come first. */
  heldTotal: number
  rows: SecurityRowDto[]
}

/** The securities list as of `date`, all pages of it (FEAT-COMMODITIES 1). */
export function useSecurities(date: Ref<string>) {
  const client = useClient()
  const prefs = usePrefsStore()
  const language = computed(() => prefs.language)
  return useQuery<Securities, KuduCashError>({
    // Under the prices keys: what changes a price refreshes this list too.
    queryKey: computed(() => [...pricesKeys.all, 'securities', date.value, language.value]),
    queryFn: async () => {
      let heldTotal = 0
      const rows = await allPages(async (offset) => {
        const page = await client.call('securities_page', {
          date: date.value,
          language: language.value,
          offset,
          limit: PAGE,
        })
        heldTotal = page.held_total
        return page
      })
      return { heldTotal, rows }
    },
    retry: false,
  })
}

/**
 * The accounts that use a security, and its number of prices (FEAT-COMMODITIES 3.4). Asks
 * nothing while `id` is empty: a currency has no usage.
 */
export function useSecurityUsage(id: Ref<string>) {
  const client = useClient()
  return useQuery<SecurityUsageDto, KuduCashError>({
    queryKey: computed(() => ['security_usage', id.value]),
    queryFn: () => client.call('security_usage', { id: id.value, today: localToday() }),
    enabled: computed(() => id.value !== ''),
    retry: false,
  })
}

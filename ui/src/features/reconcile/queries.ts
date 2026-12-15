import { useQueries, useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, ref, watch, type Ref } from 'vue'
import { useClient } from '@/api/index'
import type { KuduCashError } from '@/api/errors'
import type {
  ReconcilePageDto,
  ReconcileQueryDto,
  ReconcileRowDto,
  ReconcileStartDto,
  ReconcileSummaryDto,
  SignModeDto,
} from '@/api/generated/types'
import { localToday } from '@/api/queries'

/** Rows per request: a few screens, well under the 500 cap (NFR-PERFORMANCE 3.1). */
export const RECONCILE_PAGE = 200
/** Pages kept in memory; the least recently used go first. */
const MAX_PAGES = 8

export const reconcileKeys = {
  all: (account: string) => ['reconcile', account] as const,
  start: (account: string, sign: SignModeDto, today: string) =>
    ['reconcile', account, 'start', sign, today] as const,
  summary: (account: string, includeLater: boolean) =>
    ['reconcile', account, 'summary', includeLater] as const,
  page: (q: ReconcileQueryDto, offset: number) =>
    ['reconcile', q.account, 'page', q, offset] as const,
}

/** What the statement dialog shows (FEAT-RECONCILE 3.1, 3.2). */
export function useReconcileStart(account: Ref<string | null>, sign: Ref<SignModeDto>) {
  const client = useClient()
  return useQuery<ReconcileStartDto, KuduCashError>({
    queryKey: computed(() => reconcileKeys.start(account.value ?? '', sign.value, localToday())),
    queryFn: () =>
      client.call('reconcile_start', {
        account: account.value ?? '',
        sign: sign.value,
        today: localToday(),
      }),
    enabled: computed(() => account.value !== null),
    // Each opening reads the book as it is now.
    staleTime: 0,
    gcTime: 0,
  })
}

/** The summary bar (FEAT-RECONCILE 4.3); every figure comes from the core. */
export function useReconcileSummary(
  account: Ref<string>,
  includeLater: Ref<boolean>,
  enabled: Ref<boolean>,
) {
  const client = useClient()
  return useQuery<ReconcileSummaryDto, KuduCashError>({
    queryKey: computed(() => reconcileKeys.summary(account.value, includeLater.value)),
    queryFn: () =>
      client.call(
        'reconcile_summary',
        { account: account.value, include_later: includeLater.value },
        { background: true },
      ),
    enabled,
    retry: false,
  })
}

/**
 * The reconcile list as a sparse list, like the register's (FEAT-REGISTER 11.1): one slot
 * per matching row, `null` until its page arrives.
 */
export function useReconcilePages(query: Ref<ReconcileQueryDto>, enabled: Ref<boolean>) {
  const client = useClient()
  const pages = ref<number[]>([0])
  const known = ref<{ total: number; matched: number } | null>(null)
  watch(
    () => JSON.stringify(query.value),
    () => {
      pages.value = [0]
      known.value = null
    },
  )

  function setRange(start: number, end: number): void {
    const last = known.value === null ? Infinity : Math.max(known.value.matched - 1, 0)
    const from = Math.max(start - RECONCILE_PAGE, 0)
    const to = Math.min(end + RECONCILE_PAGE, last)
    const wanted: number[] = []
    for (
      let offset = Math.floor(from / RECONCILE_PAGE) * RECONCILE_PAGE;
      offset <= to;
      offset += RECONCILE_PAGE
    ) {
      wanted.push(offset)
    }
    const kept = pages.value.filter((p) => !wanted.includes(p))
    pages.value = [...kept, ...wanted].slice(-MAX_PAGES)
  }

  const results = useQueries({
    queries: computed(() =>
      pages.value.map((offset) => ({
        queryKey: reconcileKeys.page(query.value, offset),
        queryFn: () =>
          client.call(
            'reconcile_page',
            { query: query.value, offset, limit: RECONCILE_PAGE },
            { background: true },
          ),
        enabled: enabled.value,
        retry: false,
      })),
    ),
  })

  watch(
    results,
    (list) => {
      let newest: { at: number; page: ReconcilePageDto } | null = null
      for (const r of list) {
        if (r.data && (newest === null || r.dataUpdatedAt > newest.at)) {
          newest = { at: r.dataUpdatedAt, page: r.data }
        }
      }
      if (newest) known.value = { total: newest.page.total, matched: newest.page.matched }
    },
    { immediate: true },
  )

  const rows = computed<readonly (ReconcileRowDto | null)[]>(() => {
    const out = new Array<ReconcileRowDto | null>(known.value?.matched ?? 0).fill(null)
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
    total: computed(() => known.value?.total ?? 0),
    matched: computed(() => known.value?.matched ?? 0),
    isPending: computed(
      () => enabled.value && known.value === null && !results.value.some((r) => r.isError),
    ),
    isError: computed(() => results.value.some((r) => r.isError)),
    error: computed(() => results.value.find((r) => r.error)?.error ?? null),
    refetch: () => Promise.all(results.value.map((r) => r.refetch())),
    setRange,
  }
}

/** After a reconcile command: what it changed is shown fresh everywhere (M7d decision 14). */
export function useRefreshReconcile() {
  const queryClient = useQueryClient()
  return () => queryClient.invalidateQueries()
}

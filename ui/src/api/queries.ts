import {
  QueryClient,
  useMutation,
  useQuery,
  type MutationFunction,
  type UseMutationReturnType,
  type UseQueryReturnType,
} from '@tanstack/vue-query'
import { useConnectionStore } from '@/stores/connection'
import type { Ref } from 'vue'
import { KuduCashError } from './errors'
import type {
  AccountDto,
  BookOverviewDto,
  CategoryPeriodDto,
  CommodityDto,
  RegisterQueryDto,
  RegisterScopeDto,
  SidebarBalancesDto,
  SignModeDto,
} from './generated/types'
import { useClient } from './index'

export const PAGE = 500

export const queryKeys = {
  overview: ['overview'] as const,
  accounts: ['accounts'] as const,
  commodities: ['commodities'] as const,
  sidebar: (today: string, period: CategoryPeriodDto, sign: SignModeDto) =>
    ['sidebar', today, period, sign] as const,
  peekUndo: ['peek_undo'] as const,
  register: (q: RegisterQueryDto) => ['register', q] as const,
  registerSummary: (scope: RegisterScopeDto, sign: SignModeDto, today: string) =>
    ['register_summary', scope, sign, today] as const,
  peekRedo: ['peek_redo'] as const,
  descriptionSuggestions: (account: string, query: string) =>
    ['description_suggestions', account, query] as const,
}

/** Session and contract errors don't heal by retrying; network errors may. */
export function retryPolicy(failures: number, error: unknown): boolean {
  if (error instanceof KuduCashError && (error.isSession || !error.code.startsWith('client.'))) {
    return false
  }
  return failures < 2
}

export function createQueryClient(): QueryClient {
  return new QueryClient({
    defaultOptions: {
      queries: { retry: retryPolicy, networkMode: 'always', refetchOnWindowFocus: false },
      mutations: { retry: false, networkMode: 'always' },
    },
  })
}

/**
 * A mutation that refuses to start while the server is unreachable (UX-APP-SHELL 11.2):
 * it rejects with `client.offline` and sends nothing. Every edit goes through it.
 */
export function useKuduCashMutation<TData, TVariables = void>(
  options: { mutationFn: MutationFunction<TData, TVariables> },
  queryClient?: QueryClient,
): UseMutationReturnType<TData, KuduCashError, TVariables, unknown> {
  const connection = useConnectionStore()
  return useMutation<TData, KuduCashError, TVariables>(
    {
      mutationFn: async (variables, context) => {
        if (connection.readOnly) throw new KuduCashError(connection.blockedCode)
        return await options.mutationFn(variables, context)
      },
    },
    queryClient,
  )
}

/** Every page of a paged list, in order (NFR-PERFORMANCE 3.1: at most 500 per call). */
export async function allPages<T>(
  fetchPage: (offset: number) => Promise<{ total: number; rows: T[] }>,
): Promise<T[]> {
  const rows: T[] = []
  for (;;) {
    const page = await fetchPage(rows.length)
    rows.push(...page.rows)
    if (page.rows.length === 0 || rows.length >= page.total) return rows
  }
}

export function useBookOverview(): UseQueryReturnType<BookOverviewDto, KuduCashError> {
  const client = useClient()
  return useQuery({
    queryKey: queryKeys.overview,
    queryFn: () => client.call('book_overview', {}, { background: true }),
  })
}

export function useAllAccounts(): UseQueryReturnType<AccountDto[], KuduCashError> {
  const client = useClient()
  return useQuery({
    queryKey: queryKeys.accounts,
    queryFn: () =>
      allPages((offset) =>
        client.call('list_accounts', { offset, limit: PAGE }, { background: true }),
      ),
  })
}

export function useAllCommodities(): UseQueryReturnType<CommodityDto[], KuduCashError> {
  const client = useClient()
  return useQuery({
    queryKey: queryKeys.commodities,
    queryFn: () =>
      allPages((offset) =>
        client.call('list_commodities', { offset, limit: PAGE }, { background: true }),
      ),
  })
}

/** The device's local date as `YYYY-MM-DD`. */
export function localToday(now: Date = new Date()): string {
  const p = (n: number) => String(n).padStart(2, '0')
  return `${String(now.getFullYear())}-${p(now.getMonth() + 1)}-${p(now.getDate())}`
}

export function useSidebarBalances(
  period: Ref<CategoryPeriodDto>,
  sign: Ref<SignModeDto>,
): UseQueryReturnType<SidebarBalancesDto, KuduCashError> {
  const client = useClient()
  return useQuery({
    queryKey: ['sidebar', period, sign] as const,
    queryFn: async () => {
      const today = localToday()
      const first = await client.call(
        'sidebar_balances',
        { today, period: period.value, sign_mode: sign.value, offset: 0, limit: PAGE },
        { background: true },
      )
      const rows = [...first.rows]
      while (rows.length < first.total) {
        const next = await client.call(
          'sidebar_balances',
          { today, period: period.value, sign_mode: sign.value, offset: rows.length, limit: PAGE },
          { background: true },
        )
        if (next.rows.length === 0) break
        rows.push(...next.rows)
      }
      return { ...first, offset: 0, rows }
    },
  })
}

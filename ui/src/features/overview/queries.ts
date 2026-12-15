import { useQuery, type UseQueryReturnType } from '@tanstack/vue-query'
import { useClient } from '@/api'
import type { KuduCashError } from '@/api/errors'
import type {
  DateText,
  OverviewAttentionDto,
  OverviewFigureDto,
  OverviewFigureResultDto,
  OverviewPeriodDto,
  SearchResultRowDto,
} from '@/api/generated/types'

/** How many transactions Recently added shows. */
export const RECENT_COUNT = 10

/**
 * All keys start with `overview`; `today` is part of each, so a new day is a new entry, and the
 * key figures' period too, so changing the preference asks again.
 */
export const overviewKeys = {
  figure: (figure: OverviewFigureDto, today: DateText, period: OverviewPeriodDto) =>
    ['overview', 'figure', figure, today, period] as const,
  attention: (today: DateText) => ['overview', 'attention', today] as const,
  recent: (today: DateText) => ['overview', 'recent', today] as const,
}

// The default staleTime of 0 refetches on mount. Mutations outside the book commands (the price
// dialog) invalidate the `overview` prefix themselves.

/** One key figure; they may arrive later than the rest (FEAT-OVERVIEW 2.5). */
export function useOverviewFigure(
  figure: OverviewFigureDto,
  today: DateText,
  period: OverviewPeriodDto,
): UseQueryReturnType<OverviewFigureResultDto, KuduCashError> {
  const client = useClient()
  return useQuery<OverviewFigureResultDto, KuduCashError>({
    queryKey: overviewKeys.figure(figure, today, period),
    queryFn: () => client.call('overview_figures', { today, figure, period }),
  })
}

/** What needs attention: prices, unfinished reconciliations and the coming week. */
export function useOverviewAttention(
  today: DateText,
): UseQueryReturnType<OverviewAttentionDto, KuduCashError> {
  const client = useClient()
  return useQuery<OverviewAttentionDto, KuduCashError>({
    queryKey: overviewKeys.attention(today),
    queryFn: () => client.call('overview_attention', { today }),
  })
}

/** The last transactions entered. */
export function useRecentTransactions(
  today: DateText,
): UseQueryReturnType<SearchResultRowDto[], KuduCashError> {
  const client = useClient()
  return useQuery<SearchResultRowDto[], KuduCashError>({
    queryKey: overviewKeys.recent(today),
    queryFn: () => client.call('recent_transactions', { today, limit: RECENT_COUNT }),
  })
}

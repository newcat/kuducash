import { keepPreviousData, useQuery, type UseQueryReturnType } from '@tanstack/vue-query'
import { computed, type Ref } from 'vue'
import { useClient } from '@/api'
import type { Request, Response } from '@/api/client'
import type { KuduCashError } from '@/api/errors'

/** The four report operations (FEAT-REPORTS-BASIC 10). */
export type ReportOp =
  | 'report_net_worth'
  | 'report_income_and_spending'
  | 'report_where_the_money_goes'
  | 'report_spending_over_time'

export type RequestOf<Op extends ReportOp> = Request<Op>
export type ResponseOf<Op extends ReportOp> = Response<Op>

export const reportKeys = {
  /** The request holds the period and `today`, so each has a cache entry of its own. */
  one: (name: ReportOp, request: unknown) => ['report', name, request] as const,
}

/**
 * One report. The key holds the whole request (period, side, category and `today`), so a response
 * that arrives after the period changed fills its own entry and never replaces what the new
 * period shows (FEAT-REPORTS-BASIC 9.3). While the new period loads, the old data stays.
 */
export function useReport<Op extends ReportOp>(
  name: Op,
  request: Ref<RequestOf<Op>>,
): UseQueryReturnType<ResponseOf<Op>, KuduCashError> {
  const client = useClient()
  return useQuery<ResponseOf<Op>, KuduCashError>({
    queryKey: computed(() => reportKeys.one(name, request.value)),
    queryFn: () => client.call(name, request.value),
    placeholderData: keepPreviousData,
  })
}

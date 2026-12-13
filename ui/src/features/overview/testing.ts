/** Shared fixtures of the Overview's tests. */
import type {
  OverviewAttentionDto,
  OverviewFigureDto,
  OverviewFigureResultDto,
  SearchResultRowDto,
} from '@/api/generated/types'
import type { MockHandlers } from '@/api/mock'
import { openBookHandlers } from '@/test/shell'

/** Nothing needs attention. */
export const noAttention: OverviewAttentionDto = {
  missing_prices: [],
  stale_prices: [],
  reconciliations: [],
  coming_up_total: 0,
  coming_up: [],
}

const fail = (v: unknown) => {
  if (v instanceof Error) throw v
}

/**
 * An open book that answers the three Overview operations: an empty book unless `figures` say
 * otherwise, nothing needing attention and no recent transactions. An `Error` is thrown.
 */
export function overviewHandlers(
  o: {
    figures?: Partial<Record<OverviewFigureDto, OverviewFigureResultDto | Error>>
    attention?: OverviewAttentionDto | Error
    recent?: SearchResultRowDto[] | Error
  } & MockHandlers = {},
): MockHandlers {
  const { figures = {}, attention = noAttention, recent = [], ...over } = o
  return openBookHandlers({
    overview_figures: (r) => {
      const v = figures[r.figure] ?? ({ kind: 'empty_book' } as const)
      fail(v)
      return v as OverviewFigureResultDto
    },
    overview_attention: () => {
      fail(attention)
      return attention as OverviewAttentionDto
    },
    recent_transactions: (r) => {
      fail(recent)
      return (recent as SearchResultRowDto[]).slice(0, r.limit)
    },
    ...over,
  })
}

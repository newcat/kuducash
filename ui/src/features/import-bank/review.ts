import { useQueries, useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, ref, watch, type Ref } from 'vue'
import { useClient } from '@/api'
import type {
  LineFilterDto,
  LineRowDto,
  ReviewSummaryDto,
  StatementLinesDto,
} from '@/api/generated/types'

/** Rows per `statement_lines` request: a few screens, well under the 500 cap. */
export const REVIEW_PAGE = 200
/** Pages kept in memory; the least recently used go first. */
const MAX_PAGES = 8

export const reviewKeys = {
  /** Every page of the source's lines, for invalidating after a change. */
  lines: (source: string) => ['statement_lines', source] as const,
  page: (source: string, filter: LineFilterDto, text: string, offset: number) =>
    ['statement_lines', source, filter, text, offset] as const,
  summary: (source: string) => ['statement_summary', source] as const,
}

/**
 * The review's lines as a sparse list (like the register's rows): one slot per matching
 * line, `null` until its page arrives; only the pages around the visible range are fetched.
 */
export function useReviewLines(source: Ref<string>, filter: Ref<LineFilterDto>, text: Ref<string>) {
  const client = useClient()
  const pages = ref<number[]>([0])
  const known = ref<StatementLinesDto['counts'] | null>(null)
  const total = ref(0)

  watch([source, filter, text], () => {
    pages.value = [0]
  })

  function setRange(start: number, end: number): void {
    const last = Math.max(total.value - 1, 0)
    const from = Math.max(start - REVIEW_PAGE, 0)
    const to = Math.min(end + REVIEW_PAGE, total.value === 0 ? Infinity : last)
    const wanted: number[] = []
    for (
      let offset = Math.floor(from / REVIEW_PAGE) * REVIEW_PAGE;
      offset <= to;
      offset += REVIEW_PAGE
    ) {
      wanted.push(offset)
    }
    const kept = pages.value.filter((p) => !wanted.includes(p))
    pages.value = [...kept, ...wanted].slice(-MAX_PAGES)
  }

  const results = useQueries({
    queries: computed(() =>
      pages.value.map((offset) => ({
        queryKey: reviewKeys.page(source.value, filter.value, text.value, offset),
        queryFn: async () => ({
          offset,
          page: await client.call(
            'statement_lines',
            {
              source: source.value,
              filter: filter.value,
              text: text.value,
              offset,
              limit: REVIEW_PAGE,
            },
            { background: true },
          ),
        }),
      })),
    ),
  })

  watch(
    results,
    (list) => {
      let newest: { at: number; page: StatementLinesDto } | null = null
      for (const r of list) {
        if (r.data && (newest === null || r.dataUpdatedAt > newest.at)) {
          newest = { at: r.dataUpdatedAt, page: r.data.page }
        }
      }
      if (newest) {
        known.value = newest.page.counts
        total.value = newest.page.total
      }
    },
    { immediate: true },
  )

  const rows = computed<readonly (LineRowDto | null)[]>(() => {
    const out: (LineRowDto | null)[] = new Array<LineRowDto | null>(total.value).fill(null)
    for (const r of results.value) {
      const d = r.data
      if (!d) continue
      d.page.rows.forEach((row, i) => {
        if (d.offset + i < out.length) out[d.offset + i] = row
      })
    }
    return out
  })

  return {
    rows,
    total: computed(() => total.value),
    counts: computed(() => known.value),
    isPending: computed(() => known.value === null && !results.value.some((r) => r.isError)),
    isError: computed(() => results.value.some((r) => r.isError)),
    refetch: () => Promise.all(results.value.map((r) => r.refetch())),
    setRange,
  }
}

/** The summary of the review, seeded with the one `statement_open` returned. */
export function useReviewSummary(source: Ref<string>, seed: ReviewSummaryDto) {
  const client = useClient()
  const queryClient = useQueryClient()
  const query = useQuery({
    queryKey: computed(() => reviewKeys.summary(source.value)),
    queryFn: () => client.call('statement_summary', { source: source.value }, { background: true }),
    initialData: seed,
    // The seed is fresh; later changes come back from the mutations.
    staleTime: Infinity,
  })
  /** A change returned the new summary: show it and reload the lines. */
  async function changed(summary: ReviewSummaryDto): Promise<void> {
    queryClient.setQueryData(reviewKeys.summary(source.value), summary)
    await queryClient.invalidateQueries({ queryKey: reviewKeys.lines(source.value) })
  }
  return { summary: computed(() => query.data.value), changed }
}

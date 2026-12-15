import { keepPreviousData, useQuery } from '@tanstack/vue-query'
import { computed, type Ref } from 'vue'
import { useClient } from '@/api/index'
import type { KuduCashError } from '@/api/errors'
import type { CsvColumnsDto, CsvLayoutDto, CsvPreviewDto } from '@/api/generated/types'

export const csvKeys = {
  preview: (source: string, layout: CsvLayoutDto) => ['csv-preview', source, layout] as const,
}

const same = (a: CsvLayoutDto, b: CsvLayoutDto) => JSON.stringify(a) === JSON.stringify(b)

/**
 * The preview of the Columns step for `layout` (FEAT-IMPORT-CSV 3.1). The answer that came
 * with the step is the first preview, so opening it makes no second request; while a change is
 * being read the previous preview stays on screen. The core splits the file again only when
 * the file settings changed, so a role change is quick.
 */
export function useCsvPreview(
  source: Ref<string>,
  layout: Ref<CsvLayoutDto>,
  today: string,
  initial: CsvColumnsDto,
) {
  const client = useClient()
  return useQuery<CsvPreviewDto, KuduCashError>({
    queryKey: computed(() => csvKeys.preview(source.value, layout.value)),
    queryFn: () =>
      client.call('statement_csv_preview', {
        source: source.value,
        layout: layout.value,
        today,
      }),
    initialData: () => (same(layout.value, initial.layout) ? initial.preview : undefined),
    // The same layout of the same file always reads the same.
    staleTime: Infinity,
    placeholderData: keepPreviousData,
    retry: false,
  })
}

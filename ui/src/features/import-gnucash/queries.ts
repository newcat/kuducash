import { ref, type Ref } from 'vue'
import type { KuduCashClient } from '@/api/client'
import type {
  ImportItemDto,
  ImportListDto,
  ImportPhaseDto,
  ImportTextsDto,
} from '@/api/generated/types'
import type { Translate } from '@/i18n/context'

/** How often the phase is asked for while a check or import runs (NFR-PERFORMANCE 2.2). */
export const PROGRESS_MS = 250
/** The largest page of `import_items` (NFR-PERFORMANCE-AC3). */
export const PAGE = 500

/** The texts the core writes into the book, in the UI language (FEAT-IMPORT-GNUCASH 5.6).
 * The placeholders `{field}`, `{text}` and `{account}` are filled in by the core. */
export function importTexts(t: Translate): ImportTextsDto {
  const keep = { field: '{field}', text: '{text}', account: '{account}' }
  return {
    unnamed_account: t('import.texts.unnamed_account'),
    voided_in_gnucash: t('import.texts.voided_in_gnucash'),
    in_gnucash: t('import.texts.in_gnucash', keep),
    labels: [
      t('import.texts.label_name'),
      t('import.texts.label_code'),
      t('import.texts.label_description'),
      t('import.texts.label_number'),
      t('import.texts.label_description'),
      t('import.texts.label_memo', keep),
      t('import.texts.label_action', keep),
    ],
  }
}

export interface ImportJob<T> {
  result: Promise<T>
  /** The current phase and its progress; null before the first answer. */
  progress: Ref<{ phase: ImportPhaseDto; done: number; total: number } | null>
  /** Asks the core to stop; the result then fails with `import.cancelled`. */
  cancel(): Promise<void>
}

/** The operations that report a job's progress and stop it. */
export interface JobOperations {
  progress: 'import_progress' | 'statement_progress'
  cancel: 'cancel_import' | 'cancel_statement'
}
const GNUCASH_JOB: JobOperations = { progress: 'import_progress', cancel: 'cancel_import' }

/** Runs a check or an import on `source`, polling its progress until it ends. */
export function runImportJob<T>(
  client: KuduCashClient,
  source: string,
  start: () => Promise<T>,
  ops: JobOperations = GNUCASH_JOB,
): ImportJob<T> {
  const progress: ImportJob<T>['progress'] = ref(null)
  // An object, so the loop sees the change made when the job ends.
  const state: { polling: boolean } = { polling: true }
  const stillPolling = (): boolean => state.polling
  const poll = async (): Promise<void> => {
    while (state.polling) {
      await new Promise((resolve) => setTimeout(resolve, PROGRESS_MS))
      if (!stillPolling()) break
      try {
        const p = await client.call(ops.progress, { source }, { background: true })
        if (stillPolling()) progress.value = p
      } catch {
        // A missed answer only delays the next phase shown.
      }
    }
  }
  void poll()
  const result = start().finally(() => {
    state.polling = false
  })
  return {
    result,
    progress,
    async cancel() {
      await client.call(ops.cancel, { source }, { background: true })
    },
  }
}

/** Every item of one list of the last check, page by page. */
export async function allItems(
  client: KuduCashClient,
  source: string,
  list: ImportListDto,
): Promise<ImportItemDto[]> {
  const items: ImportItemDto[] = []
  for (;;) {
    const page = await client.call('import_items', {
      source,
      list,
      offset: items.length,
      limit: PAGE,
    })
    items.push(...page.items)
    if (page.items.length === 0 || items.length >= page.total) return items
  }
}

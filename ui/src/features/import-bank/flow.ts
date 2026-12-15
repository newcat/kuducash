import { computed, onBeforeUnmount, ref, shallowRef } from 'vue'
import { useI18n } from 'vue-i18n'
import { useClient } from '@/api'
import { KuduCashError } from '@/api/errors'
import type {
  ImportBankFileDto,
  CsvColumnsDto,
  CsvLayoutDto,
  CsvReviewedDto,
  ReviewSummaryDto,
  StatementInfoDto,
  StatementOpenDto,
} from '@/api/generated/types'
import type { ImportJob } from '@/features/import-gnucash/queries'
import { localToday } from '@/api/queries'
import { useFormat } from '@/i18n/context'
import { usePlatform } from '@/platform/platform'
import { useFailureReport } from '@/shell/session'
import { csvHints } from './csv/layout'
import { statementError } from './present'
import { PROGRESS_AFTER_MS, runStatementJob, statementTexts } from './queries'

/**
 * The states of the statement import view (FEAT-IMPORT-BANK 2). A state that holds a
 * `source` keeps the file registered with the core; leaving it for a state without that
 * source discards it.
 */
export type ImportFlowState =
  | { kind: 'choose'; problem: string | null }
  | { kind: 'reading'; source: string }
  | { kind: 'pick'; source: string; statements: StatementInfoDto[] }
  | { kind: 'propose'; source: string; account: string }
  | { kind: 'wrong_currency'; source: string; statement: string; currency: string }
  /** The file can't be used; `message` says why and what to do. */
  | { kind: 'error'; code: string; message: string }
  /** Nothing to review: no lines at all, or every line is already in the book. */
  | { kind: 'empty'; source: string; why: 'no_lines' | 'all_imported' }
  /** `csv` is how a CSV file was read: the layout, and whether it is the account's saved one. */
  | { kind: 'review'; source: string; summary: ReviewSummaryDto; csv: CsvReviewedDto | null }
  /** A CSV file needs its columns chosen or checked (FEAT-IMPORT-CSV 1.3). */
  | { kind: 'columns'; source: string; columns: CsvColumnsDto }
  | { kind: 'result'; source: string; done: Extract<ImportBankFileDto, { kind: 'done' }> }

/** The source a state holds, if any. */
export function sourceOf(s: ImportFlowState): string | null {
  return 'source' in s ? s.source : null
}

/** Where a `statement_open` answer leads (sections 2.3, 2.4, 1.5 and the empty states). */
export function afterOpen(source: string, dto: StatementOpenDto): ImportFlowState {
  switch (dto.kind) {
    case 'choose':
      return { kind: 'pick', source, statements: dto.statements }
    case 'propose_account':
      return { kind: 'propose', source, account: dto.account }
    case 'wrong_currency':
      return { kind: 'wrong_currency', source, statement: dto.statement, currency: dto.account }
    case 'review': {
      const s = dto.summary
      if (s.lines === 0) return { kind: 'empty', source, why: 'no_lines' }
      if (s.already_imported === s.lines) return { kind: 'empty', source, why: 'all_imported' }
      return { kind: 'review', source, summary: s, csv: dto.csv }
    }
    case 'csv_columns':
      return { kind: 'columns', source, columns: dto.columns }
  }
}

/**
 * The import view's flow for the target account `accountId`: choosing or uploading the
 * file, reading it, and what follows until the review (section 2). `initialSource` is a
 * file chosen before the view opened (a dropped file, the target account dialog).
 */
export function useStatementFlow(accountId: string, initialSource: string | null) {
  const i18n = useI18n()
  const t = (k: string, p?: Record<string, string>) => i18n.t(k, p ?? {})
  const client = useClient()
  const platform = usePlatform()
  const report = useFailureReport()
  const format = useFormat()

  const state = shallowRef<ImportFlowState>({ kind: 'choose', problem: null })
  /** The account the statement goes into; "Use {account}" changes it. */
  const target = ref(accountId)
  const job = shallowRef<ImportJob<unknown> | null>(null)
  /** Reading has taken longer than 300 ms: progress and Cancel are shown. */
  const slow = ref(false)
  /** A file is being registered (a web upload can take a while). */
  const busy = ref(false)
  let timer: ReturnType<typeof setTimeout> | undefined

  function discardSource(source: string): void {
    client.call('discard_statement_source', { source }).catch(() => undefined)
  }

  /** Moves to `next`; a source it no longer holds is discarded. */
  function go(next: ImportFlowState): void {
    const before = sourceOf(state.value)
    state.value = next
    if (before !== null && before !== sourceOf(next)) discardSource(before)
    if (next.kind !== 'reading') {
      clearTimeout(timer)
      slow.value = false
    }
  }

  function fail(e: unknown): void {
    const err = KuduCashError.from(e)
    // Cancelled: back to choosing, without a message.
    go(
      err.code === 'import.cancelled'
        ? { kind: 'choose', problem: null }
        : {
            kind: 'error',
            code: err.code,
            message: statementError(
              err,
              (k, p) => t(k, p),
              (k) => i18n.te(k),
            ),
          },
    )
    if (err.isSession || err.code === 'client.network') report(e)
  }

  async function open(
    source: string,
    opts: {
      statement?: number | null
      keepAccount?: boolean
      account?: string
      /** The layout chosen in the Columns step (FEAT-IMPORT-CSV 1). */
      layout?: CsvLayoutDto
    } = {},
  ): Promise<void> {
    if (opts.account !== undefined) target.value = opts.account
    go({ kind: 'reading', source })
    clearTimeout(timer)
    timer = setTimeout(() => {
      slow.value = true
    }, PROGRESS_AFTER_MS)
    const j = runStatementJob(client, source, () =>
      client.call('statement_open', {
        source,
        account: target.value,
        statement: opts.statement ?? null,
        keep_account: opts.keepAccount ?? false,
        texts: statementTexts((k, p) => t(k, p)),
        // The core ignores this for OFX and CAMT files.
        csv: { layout: opts.layout ?? null, hints: csvHints(format.value, localToday()) },
      }),
    )
    job.value = j
    try {
      const dto = await j.result
      // Another choice was made meanwhile (cancel, a newer file): this answer is stale.
      if (state.value.kind === 'reading' && state.value.source === source) {
        go(afterOpen(source, dto))
      }
    } catch (e) {
      if (state.value.kind === 'reading' && state.value.source === source) {
        // An unreadable file has no use for its source: the error state doesn't hold it.
        fail(e)
      }
    } finally {
      if (job.value === j) job.value = null
    }
  }

  /** Registers a chosen path or uploaded file and reads it. */
  async function register(input: { path: string } | { file: File }): Promise<void> {
    busy.value = true
    try {
      const source = await client.createImportSource(input, 'statement')
      await open(source.source)
    } catch (e) {
      fail(e)
    } finally {
      busy.value = false
    }
  }

  /** Desktop: the native dialog. Web mode has no dialog and uploads instead. */
  async function chooseFile(): Promise<void> {
    try {
      const path = await platform.chooseStatementFile()
      if (path !== null) await register({ path })
    } catch (e) {
      fail(e)
    }
  }
  async function upload(file: File): Promise<void> {
    await register({ file })
  }

  const held = () => sourceOf(state.value)
  async function pick(index: number): Promise<void> {
    const source = held()
    if (source !== null) await open(source, { statement: index })
  }
  /** "Use {account}": the account the file belongs to becomes the target (1.5). */
  async function useProposed(): Promise<void> {
    const s = state.value
    if (s.kind === 'propose') await open(s.source, { account: s.account })
  }
  /** "Keep {account}": review into the account the flow started with. */
  async function keepAccount(): Promise<void> {
    const s = state.value
    if (s.kind === 'propose') await open(s.source, { keepAccount: true })
  }
  /** After a wrong currency: the same file into another account. */
  async function chooseAccount(account: string): Promise<void> {
    const source = held()
    if (source !== null) await open(source, { account })
  }
  /** Continue in the Columns step: the file is read with the chosen layout. */
  async function continueWithLayout(layout: CsvLayoutDto): Promise<void> {
    const s = state.value
    if (s.kind === 'columns') await open(s.source, { layout })
  }
  /**
   * From a CSV review back to the Columns step with the layout it was read with
   * (FEAT-IMPORT-CSV 1.3, 5.2). The core keeps the decisions for lines read the same way.
   */
  async function changeColumns(): Promise<void> {
    const s = state.value
    if (s.kind !== 'review' || s.csv === null) return
    const { source } = s
    const layout = s.csv.layout
    try {
      const preview = await client.call('statement_csv_preview', {
        source,
        layout,
        today: localToday(),
      })
      if (state.value === s) {
        go({
          kind: 'columns',
          source,
          columns: { layout, looks_different: false, date_ambiguous: false, preview },
        })
      }
    } catch (e) {
      fail(e)
    }
  }
  /** Back to choosing a file (the source is discarded). */
  function chooseAnother(): void {
    go({ kind: 'choose', problem: null })
  }
  function cancel(): void {
    job.value?.cancel().catch(report)
  }
  /** Leaves the flow: the source goes. */
  function discard(): void {
    clearTimeout(timer)
    const source = held()
    if (source !== null) discardSource(source)
    state.value = { kind: 'choose', problem: null }
  }

  if (initialSource !== null) void open(initialSource)
  onBeforeUnmount(discard)

  return {
    state,
    target,
    job,
    slow: computed(() => slow.value),
    busy: computed(() => busy.value),
    chooseFile,
    upload,
    pick,
    useProposed,
    keepAccount,
    chooseAccount,
    chooseAnother,
    continueWithLayout,
    changeColumns,
    cancel,
    discard,
    /** Replaces the file with a newer source (another drop on the same view). */
    start: (source: string) => open(source),
    go,
  }
}

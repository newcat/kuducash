import { KuduCashError } from '@/api/errors'
import type { FetchedResultDto, PriceOutcomeDto, SaveFetchedDto } from '@/api/generated/types'
import { newRunId } from '../price-providers/run-id'

/** A row to fetch: the commodity and the row currency the request names. */
export interface FetchRowInput {
  commodityId: string
  currencyId: string
}

export type RowState =
  | { kind: 'queued' }
  | { kind: 'running'; runId: string }
  | { kind: 'done'; outcome: PriceOutcomeDto }
  /** The call itself failed (no answer from the core), with the error's code. */
  | { kind: 'failed'; code: string }
  /** The result couldn't be saved any more (FEAT-PRICE-PROVIDERS 4.5). */
  | { kind: 'skipped'; reason: string }

export interface FetchSummary {
  /** Prices saved. */
  fetched: number
  /** Rows that were asked and gave no saved price. */
  failed: number
  /** The history entry of the save, or null when nothing was saved. */
  seq: number | null
}

export interface FetchRunOptions {
  rows: FetchRowInput[]
  /** Today, as the UI sees it: the date of every request. */
  date: string
  parallel: 4
  /** Rejects with `price_run.cancelled` when the run was cancelled. */
  call: (row: FetchRowInput, runId: string) => Promise<PriceOutcomeDto>
  cancel: (runId: string) => Promise<void>
  save: (results: FetchedResultDto[]) => Promise<SaveFetchedDto>
  /** `null`: the row has no state any more (it was queued and never started). */
  onChange: (commodityId: string, state: RowState | null) => void
}

/**
 * One Fetch prices run (FEAT-PRICE-PROVIDERS 4.4, 4.5): rows in order, `parallel` calls at a
 * time, then one save of every `Fetched` result. `stop()` starts no new call; the running
 * ones finish and count. `abandon()` cancels the running ones and saves nothing.
 */
export function createFetchRun(opts: FetchRunOptions): {
  start(): Promise<FetchSummary>
  stop(): void
  abandon(): void
} {
  const running = new Map<string, string>()
  const queued = new Set<string>()
  const outcomes = new Map<string, PriceOutcomeDto>()
  let attempted = 0
  let next = 0
  // Read after every await, so kept on an object: the compiler can't see other calls set them.
  const flags = { stopped: false, abandoned: false }
  const abandoned = (): boolean => flags.abandoned

  async function worker(): Promise<void> {
    while (!flags.stopped && !abandoned()) {
      const row = opts.rows[next++]
      if (!row) return
      const runId = newRunId()
      running.set(runId, row.commodityId)
      queued.delete(row.commodityId)
      opts.onChange(row.commodityId, { kind: 'running', runId })
      attempted++
      try {
        const outcome = await opts.call(row, runId)
        if (abandoned()) continue
        outcomes.set(row.commodityId, outcome)
        opts.onChange(row.commodityId, { kind: 'done', outcome })
      } catch (e) {
        if (abandoned()) continue
        const code = KuduCashError.from(e).code
        // A cancelled run was asked for: it counts as neither fetched nor failed.
        if (code === 'price_run.cancelled') {
          attempted--
          opts.onChange(row.commodityId, null)
        } else if (code === 'api.timeout') {
          const outcome: PriceOutcomeDto = { kind: 'timed_out' }
          outcomes.set(row.commodityId, outcome)
          opts.onChange(row.commodityId, { kind: 'done', outcome })
        } else {
          opts.onChange(row.commodityId, { kind: 'failed', code })
        }
      } finally {
        running.delete(runId)
      }
    }
  }

  async function start(): Promise<FetchSummary> {
    for (const row of opts.rows) {
      queued.add(row.commodityId)
      opts.onChange(row.commodityId, { kind: 'queued' })
    }
    await Promise.all(Array.from({ length: opts.parallel }, () => worker()))
    // Rows that never started (Stop) show nothing, not "Waiting".
    for (const id of queued) opts.onChange(id, null)
    const none: FetchSummary = { fetched: 0, failed: attempted, seq: null }
    if (flags.abandoned) return none
    const results: FetchedResultDto[] = []
    for (const row of opts.rows) {
      const o = outcomes.get(row.commodityId)
      if (o?.kind === 'fetched')
        results.push({
          commodity_id: row.commodityId,
          price: o.price,
          currency: o.currency,
          date: o.date,
          request_date: opts.date,
        })
    }
    if (results.length === 0) return none
    const saved = await opts.save(results)
    for (const s of saved.skipped)
      opts.onChange(s.commodity_id, { kind: 'skipped', reason: s.reason })
    return { fetched: saved.saved, failed: attempted - saved.saved, seq: saved.seq }
  }

  return {
    start,
    stop(): void {
      flags.stopped = true
    },
    abandon(): void {
      if (flags.abandoned) return
      flags.abandoned = true
      for (const runId of running.keys()) void opts.cancel(runId).catch(() => undefined)
    },
  }
}

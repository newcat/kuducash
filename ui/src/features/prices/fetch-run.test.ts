// @vitest-environment node
import { describe, expect, it, vi } from 'vitest'
import { KuduCashError } from '@/api/errors'
import type { FetchedResultDto, PriceOutcomeDto, SaveFetchedDto } from '@/api/generated/types'
import { createFetchRun, type FetchRowInput, type RowState } from './fetch-run'

const rows = (n: number): FetchRowInput[] =>
  Array.from({ length: n }, (_, i) => ({ commodityId: `c${String(i + 1)}`, currencyId: 'EUR' }))
const fetched = (price: string): PriceOutcomeDto => ({
  kind: 'fetched',
  price,
  currency: 'EUR',
  date: '2026-12-21',
  warnings: [],
})

/** A fake core whose calls stay open until the test settles them. */
function harness(
  n: number,
  over: { save?: (r: FetchedResultDto[]) => Promise<SaveFetchedDto> } = {},
) {
  const pending = new Map<
    string,
    { resolve: (o: PriceOutcomeDto) => void; reject: (e: unknown) => void; runId: string }
  >()
  const started: string[] = []
  let inFlight = 0
  let maxInFlight = 0
  const states = new Map<string, RowState>()
  const cancel = vi.fn((_runId: string) => Promise.resolve())
  const save = vi.fn(
    over.save ??
      ((r: FetchedResultDto[]) => Promise.resolve({ seq: 7, saved: r.length, skipped: [] })),
  )
  const run = createFetchRun({
    rows: rows(n),
    date: '2026-12-21',
    parallel: 4,
    call: (row, runId) => {
      started.push(row.commodityId)
      inFlight++
      maxInFlight = Math.max(maxInFlight, inFlight)
      return new Promise<PriceOutcomeDto>((resolve, reject) => {
        pending.set(row.commodityId, {
          runId,
          resolve: (o) => {
            inFlight--
            resolve(o)
          },
          reject: (e) => {
            inFlight--
            reject(e)
          },
        })
      })
    },
    cancel,
    save,
    onChange: (id, s) => {
      if (s === null) states.delete(id)
      else states.set(id, s)
    },
  })
  const tick = () => new Promise((r) => setTimeout(r, 0))
  return {
    run,
    cancel,
    save,
    started,
    states,
    pending,
    tick,
    max: () => maxInFlight,
    answer: async (id: string, o: PriceOutcomeDto) => {
      pending.get(id)?.resolve(o)
      pending.delete(id)
      await tick()
    },
  }
}

describe('createFetchRun', () => {
  it('FEAT-PRICE-PROVIDERS-AC10: at most 4 in flight', async () => {
    const h = harness(10)
    const done = h.run.start()
    await h.tick()
    expect(h.started).toHaveLength(4)
    for (let i = 1; i <= 10; i++) await h.answer(`c${String(i)}`, fetched('1'))
    await done
    expect(h.max()).toBe(4)
    expect(h.started).toHaveLength(10)
  })

  it('rows in order: calls start in row order', async () => {
    const h = harness(6)
    const done = h.run.start()
    await h.tick()
    expect(h.started).toEqual(['c1', 'c2', 'c3', 'c4'])
    await h.answer('c3', fetched('1'))
    expect(h.started).toEqual(['c1', 'c2', 'c3', 'c4', 'c5'])
    for (const id of ['c1', 'c2', 'c4', 'c5']) await h.answer(id, fetched('1'))
    expect(h.started).toEqual(['c1', 'c2', 'c3', 'c4', 'c5', 'c6'])
    await h.answer('c6', fetched('1'))
    await done
  })

  it('FEAT-PRICE-PROVIDERS-AC10: Stop after 5 finished and 4 running', async () => {
    const h = harness(10)
    const done = h.run.start()
    await h.tick()
    // 5 finish (c1 is a failure); c1..c4 start, then c5..c8 as slots free up.
    await h.answer('c1', { kind: 'timed_out' })
    for (const id of ['c2', 'c3', 'c4', 'c5']) await h.answer(id, fetched(`${id}.5`))
    expect([...h.pending.keys()].sort()).toEqual(['c6', 'c7', 'c8', 'c9'])
    h.run.stop()
    for (const id of ['c6', 'c7', 'c8', 'c9']) await h.answer(id, fetched('2'))
    const summary = await done
    expect(h.started).toHaveLength(9)
    expect(h.states.has('c10')).toBe(false)
    expect(h.cancel).not.toHaveBeenCalled()
    expect(h.save).toHaveBeenCalledTimes(1)
    const saved = h.save.mock.calls[0]?.[0] ?? []
    expect(saved.map((r) => r.commodity_id)).toEqual([
      'c2',
      'c3',
      'c4',
      'c5',
      'c6',
      'c7',
      'c8',
      'c9',
    ])
    expect(saved[0]).toEqual({
      commodity_id: 'c2',
      price: 'c2.5',
      currency: 'EUR',
      date: '2026-12-21',
      request_date: '2026-12-21',
    })
    expect(summary).toEqual({ fetched: 8, failed: 1, seq: 7 })
  })

  it('FEAT-PRICE-PROVIDERS-AC10: abandon cancels running, never saves', async () => {
    const h = harness(10)
    const done = h.run.start()
    await h.tick()
    await h.answer('c1', fetched('1'))
    const running = [...h.pending.values()].map((p) => p.runId)
    h.run.abandon()
    expect(h.cancel.mock.calls.map((c) => c[0]).sort()).toEqual([...running].sort())
    for (const p of h.pending.values()) p.reject(new KuduCashError('price_run.cancelled'))
    const summary = await done
    expect(h.save).not.toHaveBeenCalled()
    expect(h.started).toHaveLength(5)
    expect(summary.seq).toBeNull()
  })

  it('FEAT-PRICE-PROVIDERS-AC16: no fetched results → no save', async () => {
    const h = harness(2)
    const done = h.run.start()
    await h.tick()
    await h.answer('c1', { kind: 'needs_approval' })
    h.pending.get('c2')?.reject(new KuduCashError('api.timeout'))
    const summary = await done
    expect(h.save).not.toHaveBeenCalled()
    expect(summary).toEqual({ fetched: 0, failed: 2, seq: null })
    expect(h.states.get('c2')).toEqual({ kind: 'done', outcome: { kind: 'timed_out' } })
  })

  it('FEAT-PRICE-PROVIDERS-AC17: a skipped result is reported on its row and counted', async () => {
    const h = harness(2, {
      save: () =>
        Promise.resolve({
          seq: 9,
          saved: 1,
          skipped: [{ commodity_id: 'c2', reason: 'price_run.commodity_gone', field: null }],
        }),
    })
    const done = h.run.start()
    await h.tick()
    await h.answer('c1', fetched('1'))
    await h.answer('c2', fetched('2'))
    const summary = await done
    expect(h.states.get('c2')).toEqual({ kind: 'skipped', reason: 'price_run.commodity_gone' })
    expect(summary).toEqual({ fetched: 1, failed: 1, seq: 9 })
  })

  it('a call that fails for another reason is a failed row, not a fetched one', async () => {
    const h = harness(1)
    const done = h.run.start()
    await h.tick()
    h.pending.get('c1')?.reject(new KuduCashError('client.network'))
    const summary = await done
    expect(h.states.get('c1')).toEqual({ kind: 'failed', code: 'client.network' })
    expect(summary).toEqual({ fetched: 0, failed: 1, seq: null })
  })
})

describe('rows that never ran', () => {
  it('an external cancel leaves the row without a state, not Waiting', async () => {
    const h = harness(1)
    const done = h.run.start()
    await h.tick()
    h.pending.get('c1')?.reject(new KuduCashError('price_run.cancelled'))
    await done
    expect(h.states.has('c1')).toBe(false)
  })
})

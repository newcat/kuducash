/** Shared fixtures of the reconcile views' integration tests. */
import type { ReconcileRowDto, ReconcileStartDto, ReconcileSummaryDto } from '@/api/generated/types'
import type { MockHandlers } from '@/api/mock'
import { entry } from '@/features/register/testing'
import { ACCOUNTS, EUR, openBookHandlers } from '@/test/shell'

export function startDto(over: Partial<ReconcileStartDto> = {}): ReconcileStartDto {
  return {
    default_date: '2026-11-30',
    field_balance: null,
    reconciled_balance: '0',
    last: null,
    changed: null,
    since: null,
    ...over,
  }
}

export function summaryDto(over: Partial<ReconcileSummaryDto> = {}): ReconcileSummaryDto {
  return {
    statement: { date: '2026-11-30', ending_balance: '1407.50' },
    commodity: EUR,
    starting: '0',
    ticked_in: '2400.00',
    ticked_out: '-42.50',
    ending: '1407.50',
    difference: '-950.00',
    balanced: false,
    ...over,
  }
}

/** A reconcile row of `account` for `amount`, dated `date`. */
export function reconcileRow(
  id: string,
  o: {
    amount?: string
    date?: string
    desc?: string
    ticked?: boolean
    later?: boolean
    account?: string
    commodity?: string
  } = {},
): ReconcileRowDto {
  const e = entry(id, {
    amount: o.amount ?? '-12.50',
    date: o.date ?? '2026-11-05',
    desc: o.desc ?? `Row ${id}`,
    balance: null,
    account: o.account ?? 'checking',
    commodity: o.commodity ?? EUR,
    extra: { status: o.ticked ? 'cleared' : 'not_reconciled' },
  })
  return { entry: e, ticked: o.ticked ?? false, later: o.later ?? false }
}

/** The accounts of the shell, with Checking's pending statement set or not. */
export const accountsWith = (pending: { date: string; ending_balance: string } | null) =>
  ACCOUNTS.map((a) => (a.id === 'checking' ? { ...a, pending_statement: pending } : a))

/** An open book with the reconcile operations; override any of them. */
export function reconcileHandlers(over: MockHandlers = {}): MockHandlers {
  return openBookHandlers({
    reconcile_start: () => startDto(),
    start_reconciliation: (r) => {
      const a = ACCOUNTS.find((x) => x.id === r.account)
      if (!a) throw new Error(`unknown account ${r.account}`)
      return {
        value: { ...a, pending_statement: { date: r.input.date, ending_balance: r.input.balance } },
        seq: 10,
      }
    },
    ...over,
  })
}

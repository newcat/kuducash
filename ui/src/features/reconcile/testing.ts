/** Shared fixtures of the reconcile views' integration tests. */
import Decimal from 'decimal.js'
import type {
  AccountDto,
  ReconcileRowDto,
  ReconcileStartDto,
  ReconcileSummaryDto,
} from '@/api/generated/types'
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

/**
 * An open book with the reconcile operations; override any of them. A started statement
 * stays pending in the accounts list, as the core keeps it.
 */
export function reconcileHandlers(over: MockHandlers = {}): MockHandlers {
  let accounts = ACCOUNTS.map((a) => ({ ...a }))
  return openBookHandlers({
    list_accounts: (r) => ({
      total: accounts.length,
      offset: r.offset,
      rows: accounts.slice(r.offset, r.offset + r.limit),
    }),
    reconcile_start: () => startDto(),
    start_reconciliation: (r) => {
      const a = accounts.find((x) => x.id === r.account)
      if (!a) throw new Error(`unknown account ${r.account}`)
      const value = {
        ...a,
        pending_statement: { date: r.input.date, ending_balance: r.input.balance },
      }
      accounts = accounts.map((x) => (x.id === a.id ? value : x))
      return { value, seq: 10 }
    },
    ...over,
  })
}

/** A row of the fake book: its transaction id, amount, date, description and tick. */
export interface FakeRow {
  id: string
  amount: string
  date: string
  desc: string
  ticked: boolean
}

/** The rows of FEAT-RECONCILE-AC3, plus one after the statement date. */
export const AC3_ROWS: FakeRow[] = [
  { id: 't1', amount: '2400.00', date: '2026-11-03', desc: 'Salary', ticked: true },
  { id: 't2', amount: '-42.50', date: '2026-11-10', desc: 'Coffee', ticked: true },
  { id: 't3', amount: '-950.00', date: '2026-11-20', desc: 'Rent', ticked: false },
  { id: 't4', amount: '-15.00', date: '2026-12-02', desc: 'Gym', ticked: false },
]

/**
 * A book with Checking's pending statement and `rows`: ticks, the list and the summary
 * follow each other the way the core computes them (decision 5), so a test can tick and
 * watch the summary change.
 */
export function reconcileBook(
  o: {
    rows?: FakeRow[]
    statement?: { date: string; ending_balance: string }
    account?: string
    commodity?: string
    accounts?: AccountDto[]
    over?: MockHandlers
  } = {},
) {
  const rows = (o.rows ?? AC3_ROWS).map((r) => ({ ...r }))
  const statement = o.statement ?? { date: '2026-11-30', ending_balance: '1407.50' }
  const account = o.account ?? 'checking'
  const commodity = o.commodity ?? EUR
  const accounts =
    o.accounts ??
    ACCOUNTS.map((a) => (a.id === account ? { ...a, pending_statement: statement } : a))
  const shown = (includeLater: boolean) =>
    rows.filter((r) => includeLater || r.date <= statement.date)
  const summary = (includeLater: boolean): ReconcileSummaryDto => {
    const ticked = shown(includeLater).filter((r) => r.ticked)
    const tickedIn = ticked.reduce(
      (s, r) => (r.amount.startsWith('-') ? s : s.plus(r.amount)),
      new Decimal(0),
    )
    const tickedOut = ticked.reduce(
      (s, r) => (r.amount.startsWith('-') ? s.plus(r.amount) : s),
      new Decimal(0),
    )
    const difference = new Decimal(statement.ending_balance).minus(tickedIn).minus(tickedOut)
    return {
      statement,
      commodity,
      starting: '0',
      ticked_in: tickedIn.toFixed(2),
      ticked_out: tickedOut.toFixed(2),
      ending: statement.ending_balance,
      difference: difference.toFixed(2),
      balanced: difference.isZero(),
    }
  }
  const handlers = reconcileHandlers({
    list_accounts: (r) => ({ total: accounts.length, offset: r.offset, rows: accounts }),
    reconcile_summary: (r) => summary(r.include_later),
    reconcile_page: (r) => {
      const q = r.query
      const all = shown(q.include_later)
      // The core matches; this stand-in checks each term as text or, with an amount, as an amount.
      const matched = all.filter((x) =>
        q.terms.every(
          (t) =>
            x.desc.toLowerCase().includes(t.text.toLowerCase()) ||
            (t.amount !== null && new Decimal(x.amount).abs().eq(new Decimal(t.amount).abs())),
        ),
      )
      return {
        total: all.length,
        matched: matched.length,
        offset: r.offset,
        rows: matched.slice(r.offset, r.offset + r.limit).map((x) =>
          reconcileRow(x.id, {
            amount: x.amount,
            date: x.date,
            desc: x.desc,
            ticked: x.ticked,
            later: x.date > statement.date,
            account,
            commodity,
          }),
        ),
      }
    },
    set_cleared: (r) => {
      for (const x of rows) if (r.transactions.includes(x.id)) x.ticked = r.cleared
      return { value: [], seq: 11 }
    },
    save_entry: (r) => {
      const f = r.form
      const id = f.transaction ?? `n${String(rows.length + 1)}`
      const existing = rows.find((x) => x.id === id)
      if (existing) existing.desc = f.description
      else
        rows.push({
          id,
          amount: f.total.value,
          date: f.post_date,
          desc: f.description,
          ticked: r.cleared,
        })
      const txn = reconcileRow(id, {
        amount: f.total.value,
        date: f.post_date,
        desc: f.description,
      })
      return {
        value: { transaction: txn.entry.transaction, reconciled_split_changed: false },
        seq: 14,
      }
    },
    entry_form: (r) => {
      const x = rows.find((y) => y.id === r.transaction)
      if (!x) throw new Error(`unknown transaction ${r.transaction}`)
      return {
        reconciled: false,
        form: {
          transaction: x.id,
          account,
          currency: null,
          sign: r.sign,
          post_date: x.date,
          number: null,
          description: x.desc,
          total: { value: x.amount, amount: null },
          memo: '',
          notes: '',
          lines: [
            {
              split: null,
              account: 'groceries',
              memo: '',
              portion: { value: x.amount, amount: null },
            },
          ],
        },
      }
    },
    suggest_conversion: () => null,
    description_suggestions: () => [],
    finish_reconciliation: () => {
      const a = accounts.find((x) => x.id === account) as AccountDto
      return { value: { ...a, pending_statement: null, last_statement: statement }, seq: 12 }
    },
    stop_reconciliation: () => {
      const a = accounts.find((x) => x.id === account) as AccountDto
      return { value: { ...a, pending_statement: null }, seq: 13 }
    },
    ...o.over,
  })
  return { rows, handlers }
}

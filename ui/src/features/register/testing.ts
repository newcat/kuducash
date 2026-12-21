/** Shared fixtures of the register's integration tests (RegisterView.test.ts and perf). */
import { screen, within } from '@testing-library/vue'
import type {
  AccountDto,
  CommodityDto,
  RegisterEntryDto,
  RegisterSummaryDto,
  SplitDto,
} from '@/api/generated/types'
import type { MockHandlers } from '@/api/mock'
import { ACCOUNTS, mountShell, openBookHandlers, settle } from '@/test/shell'

export const EUR = 'c-eur'
export const VWCE = 'c-vwce'

export function split(account: string, amount: string): SplitDto {
  return {
    id: `s-${account}-${amount}`,
    account,
    value: amount,
    amount,
    memo: '',
    action: null,
    reconcile: { kind: 'not_reconciled' },
    bank_ref: null,
  }
}

export const neg = (a: string) => (a.startsWith('-') ? a.slice(1) : `-${a}`)

export function entry(
  id: string,
  o: {
    account?: string
    other?: string
    date?: string
    desc?: string
    amount?: string
    balance?: string | null
    commodity?: string
    extra?: Partial<RegisterEntryDto>
    splits?: SplitDto[]
  } = {},
): RegisterEntryDto {
  const amount = o.amount ?? '-12.50'
  const account = o.account ?? 'checking'
  return {
    transaction: {
      id,
      currency: EUR,
      post_date: o.date ?? '2026-03-01',
      entered_at: '2026-03-01T10:00:00Z',
      number: null,
      description: o.desc ?? `Row ${id}`,
      notes: null,
      splits: o.splits ?? [split(account, amount), split(o.other ?? 'groceries', neg(amount))],
      void: null,
    },
    amounts: [{ amount, commodity: o.commodity ?? EUR }],
    balance: o.balance === undefined ? amount : o.balance,
    status: 'not_reconciled',
    voided_amounts: [],
    lines: [],
    security: null,
    ...o.extra,
  }
}

export const money = (amount: string, commodity = EUR) => [{ amount, commodity }]

export function summary(over: Partial<RegisterSummaryDto> = {}): RegisterSummaryDto {
  return {
    balance: money('0.00'),
    cleared: money('0.00'),
    including_upcoming: null,
    has_numbers: false,
    mixed: false,
    ...over,
  }
}

export const VWCE_COMMODITY: CommodityDto = {
  id: VWCE,
  namespace: 'FUND',
  symbol: 'VWCE',
  name: 'Vanguard FTSE All-World',
  scale: 4,
  is_currency: false,
  isin: null,
  price_provider: null,
  provider_params: [],
}
export const EUR_COMMODITY: CommodityDto = {
  id: EUR,
  namespace: 'CURRENCY',
  symbol: 'EUR',
  name: 'Euro',
  scale: 2,
  is_currency: true,
  isin: null,
  price_provider: null,
  provider_params: [],
}
export const checking = ACCOUNTS.find((a) => a.id === 'checking') as AccountDto
export const BOOK: AccountDto[] = [
  ...ACCOUNTS,
  { ...checking, id: 'pocket', name: 'Pocket money', parent: 'checking' },
  { ...checking, id: 'broker', name: 'World fund', kind: 'investment', commodity: VWCE },
]

export function handlers(
  rows: (offset: number, limit: number) => { total: number; rows: RegisterEntryDto[] },
  sum: RegisterSummaryDto = summary(),
  over: MockHandlers = {},
): MockHandlers {
  return openBookHandlers({
    list_accounts: (r) => ({ total: BOOK.length, offset: r.offset, rows: BOOK }),
    list_commodities: () => ({ total: 2, offset: 0, rows: [EUR_COMMODITY, VWCE_COMMODITY] }),
    register_page: (r) => {
      const page = rows(r.offset, r.limit)
      return { total: page.total, matched: page.total, offset: r.offset, rows: page.rows }
    },
    register_summary: () => sum,
    register_position_of: (r) => {
      const all = rows(0, 500).rows
      const i = all.findIndex((e) => e.transaction.id === r.transaction)
      return i < 0 ? null : i
    },
    register_go_to_date: (r) => {
      const all = rows(0, 500).rows
      const i = all.findIndex((e) => e.transaction.post_date <= r.date)
      return i < 0 ? Math.max(all.length - 1, 0) : i
    },
    ...over,
  })
}

export const list = (all: RegisterEntryDto[]) => (offset: number, limit: number) => ({
  total: all.length,
  rows: all.slice(offset, offset + limit),
})

export async function open(path: string, h: MockHandlers) {
  const mounted = await mountShell({ path, handlers: h })
  await settle()
  return mounted
}

export const grid = () => screen.getByRole('grid')
export const bodyRows = () => within(grid()).getAllByRole('row').slice(1)

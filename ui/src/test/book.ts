/** The open book the UI tests run against: accounts, commodities and the core's answers. */
import { KuduCashError } from '@/api/errors'
import type { AccountDto, AccountClassDto, AccountKindDto } from '@/api/generated/types'
import type { MockHandlers } from '@/api/mock'

export const BOOK = { book_id: 'book-1', name: 'Household', encrypted: true, format_version: 1 }
export const EUR = 'c-eur'

function acct(
  id: string,
  name: string,
  cls: AccountClassDto,
  kind: AccountKindDto,
  extra: Partial<AccountDto> = {},
): AccountDto {
  return {
    id,
    name,
    class: cls,
    kind,
    commodity: EUR,
    parent: null,
    placeholder: false,
    hidden: false,
    code: null,
    description: null,
    notes: null,
    last_statement: null,
    pending_statement: null,
    statement_ref: null,
    csv_layout_saved: false,
    forget_csv_layout: false,
    ...extra,
  }
}

/** The sample book's accounts, with readable ids. */
export const ACCOUNTS: AccountDto[] = [
  acct('checking', 'Checking', 'asset', 'bank'),
  acct('savings', 'Savings', 'asset', 'bank'),
  acct('cash', 'Cash', 'asset', 'cash'),
  acct('aerzte', 'Ärzte', 'asset', 'bank'),
  acct('auto', 'Auto', 'asset', 'bank'),
  acct('bank10', 'Bank 10', 'asset', 'bank'),
  acct('bank2', 'Bank 2', 'asset', 'bank'),
  acct('card', 'Credit card', 'liability', 'credit_card'),
  acct('salary', 'Salary', 'income', 'category'),
  acct('food', 'Food', 'expense', 'category', { placeholder: true }),
  acct('groceries', 'Groceries', 'expense', 'category', { parent: 'food' }),
  acct('old', 'Old savings', 'asset', 'bank', { hidden: true }),
  acct('adjust', 'Adjustments', 'equity', 'other'),
  acct('opening', 'Opening balances', 'equity', 'opening_balance'),
]

/** Handlers for an open book; override any of them. */
export function openBookHandlers(over: MockHandlers = {}): MockHandlers {
  return {
    book_overview: () => ({
      book: BOOK,
      settings: {
        default_currency: EUR,
        fiscal_year_start: '01-01',
        price_policy: 'latest_on_or_before',
        stale_securities_days: 7,
        stale_currencies_days: 7,
      },
    }),
    list_accounts: (r) => ({
      total: ACCOUNTS.length,
      offset: r.offset,
      rows: ACCOUNTS.slice(r.offset, r.offset + r.limit),
    }),
    list_commodities: () => ({
      total: 1,
      offset: 0,
      rows: [
        {
          id: EUR,
          namespace: 'CURRENCY',
          symbol: 'EUR',
          name: 'Euro',
          scale: 2,
          is_currency: true,
          isin: null,
          price_provider: null,
          provider_params: [],
        },
      ],
    }),
    sidebar_balances: () => ({
      total: 1,
      offset: 0,
      rows: [
        {
          account: 'checking',
          value: { kind: 'balance', money: { amount: '3180.25', commodity: EUR } },
        },
      ],
      net_worth: {
        status: 'exact',
        known: { amount: '3180.25', commodity: EUR },
        unconverted: [],
        prices_used: [],
      },
    }),
    // An empty register for every account; register tests override these.
    register_page: (r) => ({ total: 0, matched: 0, offset: r.offset, rows: [] }),
    register_summary: () => ({
      balance: [{ amount: '0.00', commodity: EUR }],
      cleared: [{ amount: '0.00', commodity: EUR }],
      including_upcoming: null,
      has_numbers: false,
      mixed: false,
    }),
    register_position_of: () => null,
    ...over,
  }
}

export const failWith =
  (code: string, params: Record<string, string> = {}) =>
  () => {
    throw new KuduCashError(code, params)
  }

/** Fixtures of the securities tests: two broker accounts and the securities held in them. */
import type {
  AccountDto,
  CommodityDto,
  LastPriceDto,
  PriceUpdateRowDto,
  SecurityRowDto,
} from '@/api/generated/types'
import type { MockHandlers } from '@/api/mock'
import { openBookHandlers } from '@/test/book'

export function commodity(over: Partial<CommodityDto> & { id: string }): CommodityDto {
  return {
    namespace: 'OTHER',
    symbol: over.id.toUpperCase(),
    name: over.id,
    scale: 4,
    is_currency: false,
    isin: null,
    price_provider: null,
    provider_params: [],
    ...over,
  }
}

export const EURO = commodity({
  id: 'c-eur',
  namespace: 'CURRENCY',
  symbol: 'EUR',
  name: 'Euro',
  scale: 2,
  is_currency: true,
})
export const VWCE = commodity({
  id: 'c-vwce',
  namespace: 'XETRA',
  symbol: 'VWCE',
  name: 'Vanguard FTSE All-World',
  isin: 'IE00BK5BQT80',
})
/** Added with only an ISIN: the symbol is the ISIN, and there is no exchange. */
export const ISIN_ONLY = commodity({
  id: 'c-world',
  symbol: 'IE00B4L5Y983',
  name: 'iShares Core MSCI World',
  isin: 'IE00B4L5Y983',
})

export function account(id: string, name: string, over: Partial<AccountDto> = {}): AccountDto {
  return {
    id,
    name,
    class: 'asset',
    kind: 'other',
    commodity: EURO.id,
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
    ...over,
  }
}

const holding = (id: string, name: string, parent: string | null) =>
  account(id, name, { kind: 'investment', commodity: VWCE.id, parent })

export const BROKER = account('a-broker', 'My broker')
export const OLD_BROKER = account('a-old', 'Old broker')
export const SECURITY_ACCOUNTS: AccountDto[] = [
  BROKER,
  OLD_BROKER,
  holding('a-vwce', 'All-World', BROKER.id),
  holding('a-world', 'World', BROKER.id),
  holding('a-oldf', 'Old fund', OLD_BROKER.id),
]

/** An open book with the fixtures above; override any handler. */
export function securityHandlers(
  over: MockHandlers = {},
  securities: CommodityDto[] = [VWCE, ISIN_ONLY],
): MockHandlers {
  const commodities = [EURO, ...securities]
  return openBookHandlers({
    list_accounts: () => ({
      total: SECURITY_ACCOUNTS.length,
      offset: 0,
      rows: SECURITY_ACCOUNTS,
    }),
    list_commodities: () => ({ total: commodities.length, offset: 0, rows: commodities }),
    account_name_free: () => true,
    ...over,
  })
}

export const ACME = commodity({ id: 'c-acme', symbol: 'ACME', name: 'Acme Corp' })
export const OLDF = commodity({ id: 'c-oldf', symbol: 'OLDF', name: 'Old Fund' })

/** A row of `securities_page`: held with one account and no price, unless said otherwise. */
export function securityRow(
  c: CommodityDto,
  over: Partial<PriceUpdateRowDto> & { accounts?: number } = {},
): SecurityRowDto {
  const { accounts = 1, ...price } = over
  return {
    accounts,
    price: {
      commodity: c.id,
      group: 'security',
      held: true,
      quantity: '1',
      currency: EURO.id,
      last: null,
      value: null,
      has_provider_reference: false,
      ...price,
    },
  }
}

/** `securities_page` over `rows`, which list the held securities first. */
export function securitiesPage(
  rows: SecurityRowDto[],
): NonNullable<MockHandlers['securities_page']> {
  return (r) => ({
    total: rows.length,
    held_total: rows.filter((row) => row.price.held).length,
    offset: r.offset,
    rows: rows.slice(r.offset, r.offset + r.limit),
  })
}

/** A last price of `rate` EUR, entered for `date`. */
export function lastPrice(
  c: CommodityDto,
  date: string,
  rate: string,
  ageDays: number,
  stale = false,
): LastPriceDto {
  return {
    rate,
    date,
    age_days: ageDays,
    stale,
    used: [
      {
        inverse: false,
        price: {
          id: `p-${c.id}`,
          commodity: c.id,
          currency: EURO.id,
          date,
          value: rate,
          source: 'user',
          transaction: null,
          entered_at: `${date}T08:00:00Z`,
        },
      },
    ],
  }
}

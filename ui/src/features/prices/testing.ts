/** Shared fixtures of the prices views' integration tests (FEAT-PRICES). */
import Decimal from 'decimal.js'
import type {
  CommodityDto,
  PriceDto,
  PriceListRowDto,
  PriceLookupDto,
  PriceSetDto,
  PriceUpdateRowDto,
  RowPositionDto,
} from '@/api/generated/types'
import type { MockHandlers } from '@/api/mock'
import { EUR, openBookHandlers } from '@/test/book'

/** A commodity with no online price setting (FEAT-PRICE-PROVIDERS 5). */
export const NO_LOOKUP: PriceLookupDto = {
  provider: null,
  provider_name: null,
  provider_deleted: false,
  isin: null,
  params: [],
  any_providers: false,
}

export const VWCE = 'c-vwce'
export const ACME = 'c-acme'
export const USD = 'c-usd'
export const OLDF = 'c-oldf'

const currency = (id: string, symbol: string, name: string): CommodityDto => ({
  id,
  namespace: 'CURRENCY',
  symbol,
  name,
  scale: 2,
  is_currency: true,
  isin: null,
  price_provider: null,
  provider_params: [],
})
const security = (id: string, symbol: string, name: string): CommodityDto => ({
  id,
  namespace: 'XETRA',
  symbol,
  name,
  scale: 3,
  is_currency: false,
  isin: null,
  price_provider: null,
  provider_params: [],
})

export const COMMODITIES: CommodityDto[] = [
  currency(EUR, 'EUR', 'Euro'),
  currency(USD, 'USD', 'US dollar'),
  security(VWCE, 'VWCE', 'Vanguard FTSE All-World'),
  security(ACME, 'ACME', 'Acme Corp'),
  security(OLDF, 'OLDF', 'Old fund'),
]

export const money = (amount: string, commodity = EUR) => ({ amount, commodity })

export function price(
  id: string,
  commodity: string,
  currencyId: string,
  date: string,
  value: string,
  source: PriceDto['source'] = 'user',
  over: Partial<PriceDto> = {},
): PriceDto {
  return {
    id,
    commodity,
    currency: currencyId,
    date,
    value,
    source,
    transaction: source === 'transaction' ? 't1' : null,
    entered_at: `${date}T08:00:00Z`,
    ...over,
  }
}

/** The Update prices rows of FEAT-PRICES-AC1, opened on 2026-12-09. */
export function ac1Rows(): PriceUpdateRowDto[] {
  return [
    {
      commodity: ACME,
      group: 'security',
      held: true,
      quantity: '40.000',
      has_provider_reference: false,
      currency: EUR,
      last: null,
      value: null,
    },
    {
      commodity: VWCE,
      group: 'security',
      held: true,
      quantity: '12.375',
      has_provider_reference: false,
      currency: EUR,
      last: {
        rate: '95.2',
        date: '2026-11-01',
        age_days: 38,
        stale: true,
        used: [{ price: price('p-vwce', VWCE, EUR, '2026-11-01', '95.2'), inverse: false }],
      },
      value: money('1178.10'),
    },
    {
      commodity: USD,
      group: 'currency',
      held: true,
      quantity: '1250.00',
      has_provider_reference: false,
      currency: EUR,
      last: {
        rate: '0.92',
        date: '2026-12-07',
        age_days: 2,
        stale: false,
        used: [
          { price: price('p-usd', USD, EUR, '2026-12-07', '0.92', 'transaction'), inverse: false },
        ],
      },
      value: money('1150.00'),
    },
  ]
}

export const OLDF_ROW: PriceUpdateRowDto = {
  commodity: OLDF,
  group: 'security',
  held: false,
  quantity: '0.000',
  has_provider_reference: false,
  currency: EUR,
  last: null,
  value: null,
}

const committed = <T>(value: T, seq: number) => ({ value, seq })

export interface PricesBook {
  handlers: MockHandlers
  /** The rows the core would return now. */
  rows: PriceUpdateRowDto[]
  setPrice: PriceSetDto[]
}

/**
 * An open book with the update operations, stateful enough for Enter-then-undo journeys: a
 * saved price becomes the row's last price, and `undo` brings the earlier rows back. The
 * multiplication stands in for the core (the UI never does it).
 */
export function pricesBook(
  o: {
    rows?: PriceUpdateRowDto[]
    hasPriceable?: boolean
    over?: MockHandlers
    /**
     * A `User` price the next save replaces: the core keeps its id (DOM-PRICE rule 2) and
     * reports it as `replaced`.
     */
    replaces?: PriceDto
    /** Where `price_update_position` finds a commodity; defaults to its row among all rows. */
    position?: (commodity: string, showAll: boolean) => RowPositionDto | null
  } = {},
): PricesBook {
  const rows = o.rows ?? ac1Rows()
  const history: PriceUpdateRowDto[][] = []
  const book: PricesBook = { handlers: {}, rows, setPrice: [] }
  let seq = 10
  const visible = (showAll: boolean) => (showAll ? [...rows, OLDF_ROW] : rows.filter((r) => r.held))
  book.handlers = openBookHandlers({
    list_commodities: (r) => ({
      total: COMMODITIES.length,
      offset: r.offset,
      rows: COMMODITIES.slice(r.offset, r.offset + r.limit),
    }),
    price_update_page: (r) => {
      const all = visible(r.show_all)
      return {
        total: all.length,
        held_total: all.filter((x) => x.held).length,
        has_priceable: o.hasPriceable ?? true,
        offset: r.offset,
        rows: all.slice(r.offset, r.offset + r.limit),
      }
    },
    price_update_position: (r) => {
      if (o.position) return o.position(r.commodity, r.show_all)
      const i = visible(r.show_all).findIndex((x) => x.commodity === r.commodity)
      const row = visible(r.show_all)[i]
      return row ? { position: i, held: row.held } : null
    },
    set_price: (r) => {
      history.push(structuredClone(rows))
      const saved = price(
        o.replaces?.id ?? `p-new-${String(seq)}`,
        r.draft.commodity,
        r.draft.currency,
        r.draft.date,
        r.draft.value,
        'user',
        { entered_at: `${r.draft.date}T12:00:00Z` },
      )
      const row = rows.find((x) => x.commodity === r.draft.commodity)
      if (row) {
        row.last = {
          rate: r.draft.value,
          date: r.draft.date,
          age_days: 0,
          stale: false,
          used: [{ price: saved, inverse: false }],
        }
        row.value = money(
          new Decimal(row.quantity).times(r.draft.value).toDecimalPlaces(2).toFixed(2),
          row.currency,
        )
      }
      const result: PriceSetDto = { price: saved, replaced: o.replaces ?? null }
      book.setPrice.push(result)
      return committed(result, seq++)
    },
    undo: () => {
      const before = history.pop()
      if (before) rows.splice(0, rows.length, ...before)
      return committed({ key: 'history.undo', params: {} }, seq++)
    },
    peek_undo: () =>
      history.length > 0
        ? { seq: 1, command: 'set_price', summary: { key: 'history.set_price', params: {} } }
        : null,
    peek_redo: () => null,
    ...o.over,
  })
  return book
}

/** A price-list row of the listed commodity. */
export function listRow(
  p: PriceDto,
  o: { inverse?: boolean; used?: boolean; go_to_account?: string | null } = {},
): PriceListRowDto {
  return {
    price: p,
    inverse: o.inverse ?? false,
    used: o.used ?? false,
    go_to_account: o.go_to_account ?? null,
  }
}

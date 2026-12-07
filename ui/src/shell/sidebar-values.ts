import type { DateText, MoneyDto, SidebarValueDto } from '@/api/generated/types'

/** The warning icon of a row (FEAT-ACCOUNTS 3.3, 3.6). */
export type Marker = 'stale' | 'missing' | 'incomplete' | null

/** What a sidebar row shows: the core's amount, its marker and the tooltip's parts. */
export interface RowValue {
  /** Null shows "—" (a holding without a price). */
  amount: MoneyDto | null
  marker: Marker
  /** A holding's quantity and the price it was valued with. */
  holding: { quantity: MoneyDto; unitPrice: MoneyDto | null; date: DateText | null } | null
  /** What an incomplete total couldn't convert. */
  unconverted: MoneyDto[]
}

/** The presentation of one sidebar value; null when category totals are off. No arithmetic. */
export function presentValue(v: SidebarValueDto): RowValue | null {
  switch (v.kind) {
    case 'balance':
      return { amount: v.money, marker: null, holding: null, unconverted: [] }
    case 'valued': {
      const status = v.valuation.status
      return {
        amount: v.valuation.amount,
        marker: status === 'stale' ? 'stale' : status === 'missing' ? 'missing' : null,
        holding: {
          quantity: v.holding.quantity,
          unitPrice: v.holding.unit_price,
          date: v.holding.price_date,
        },
        unconverted: [],
      }
    }
    case 'aggregate':
      return {
        amount: v.aggregate.known,
        marker: v.aggregate.status === 'missing' ? 'incomplete' : null,
        holding: null,
        unconverted: v.aggregate.unconverted,
      }
    case 'not_shown':
      return null
  }
}

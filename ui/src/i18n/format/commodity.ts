import type { CommodityDto } from '@/api/generated/types'

/** What a formatter needs to know about a commodity. */
export type CommodityView =
  | { kind: 'currency'; code: string; scale: number }
  | { kind: 'security'; symbol: string; namespace: string; scale: number }

export function commodityView(c: CommodityDto): CommodityView {
  return c.is_currency
    ? { kind: 'currency', code: c.symbol, scale: c.scale }
    : { kind: 'security', symbol: c.symbol, namespace: c.namespace, scale: c.scale }
}

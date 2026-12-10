import type { AccountDto, CommodityDto } from '@/api/generated/types'

const KINDS: readonly AccountDto['kind'][] = ['bank', 'cash', 'credit_card', 'loan']

/**
 * Whether a statement can be imported into `a` (FEAT-IMPORT-BANK 1.3): a non-placeholder
 * account of kind bank, cash, credit card or loan, in a currency. The core checks the same
 * rule; this one only decides what the UI offers.
 */
export function statementEligible(a: AccountDto, commodities: readonly CommodityDto[]): boolean {
  if (a.placeholder || !KINDS.includes(a.kind)) return false
  return commodities.find((c) => c.id === a.commodity)?.is_currency === true
}

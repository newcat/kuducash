import type { AccountDto, CommodityDto } from '@/api/generated/types'
import type { ComboOption } from '@/design-system/components/menu'
import type { UiLanguage } from '@/i18n/locale'
import { buildTree, type TreeNode } from '@/shell/tree'
import { treeComboOptions } from '@/shell/tree-options'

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

/**
 * The target account dialog's options: the visible accounts a statement can be imported
 * into, in `currency` when given, as tree options in sidebar order (UX-DESIGN-SYSTEM 11).
 */
export function targetAccountOptions(
  accounts: readonly AccountDto[],
  commodities: readonly CommodityDto[],
  currency: string | undefined,
  language: UiLanguage,
): ComboOption<string>[] {
  const byId = new Map(accounts.map((a) => [a.id, a]))
  const symbolOf = (id: string) => commodities.find((c) => c.id === id)?.symbol
  const keep = (n: TreeNode) => {
    const a = byId.get(n.id)
    return (
      a !== undefined &&
      !a.hidden &&
      statementEligible(a, commodities) &&
      (currency === undefined || symbolOf(a.commodity) === currency)
    )
  }
  const tree = buildTree(accounts, { expert: false, showHidden: true, language })
  return treeComboOptions(tree, keep, { hiddenHint: null })
}

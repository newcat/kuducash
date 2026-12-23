import type { CommodityDto, SecurityBalanceDto, SecurityRowDto } from '@/api/generated/types'
import type { UiLanguage } from '@/i18n/locale'
import type { TreeNode } from '@/shell/tree'

/** A row of the securities list: a group's heading, or a security. */
export type SecurityListRow =
  { kind: 'heading'; group: 'held' | 'not_held' } | { kind: 'security'; row: SecurityRowDto }

/** The rows with a heading before each group that has any (FEAT-COMMODITIES 1.3). */
export function withGroups(rows: readonly SecurityRowDto[], heldTotal: number): SecurityListRow[] {
  const group = (name: 'held' | 'not_held', list: readonly SecurityRowDto[]): SecurityListRow[] =>
    list.length === 0
      ? []
      : [
          { kind: 'heading', group: name },
          ...list.map((row) => ({ kind: 'security' as const, row })),
        ]
  return [...group('held', rows.slice(0, heldTotal)), ...group('not_held', rows.slice(heldTotal))]
}

/** "VWCE · IE00BK5BQT80" under a name (FEAT-COMMODITIES 1.4). */
export function codeLine(c: CommodityDto, expert: boolean): string {
  const symbol = expert ? `${c.namespace}:${c.symbol}` : c.symbol
  return c.isin === null || c.isin === c.symbol ? symbol : `${symbol} · ${c.isin}`
}

/** What Details shows (FEAT-COMMODITIES 3.3); `null` is shown as "—". */
export function detailValues(c: CommodityDto) {
  return {
    name: c.name,
    symbol: c.symbol === c.isin ? null : c.symbol,
    isin: c.isin,
    exchange: c.namespace === 'OTHER' ? null : c.namespace,
    places: String(c.scale),
  }
}

export interface UsageRow {
  id: string
  /** The full name, e.g. "My broker › All-World". */
  name: string
  hidden: boolean
  balance: SecurityBalanceDto['balance']
}

/** The accounts in a security by full name, in the UI language's collation (3.4). */
export function usageRows(
  accounts: readonly SecurityBalanceDto[],
  byId: ReadonlyMap<string, TreeNode>,
  language: UiLanguage,
): UsageRow[] {
  const collator = new Intl.Collator(language, { numeric: true, sensitivity: 'base' })
  return accounts
    .flatMap((a) => {
      const node = byId.get(a.account)
      if (!node) return []
      const name = node.path ? `${node.path} › ${node.name}` : node.name
      return [{ id: a.account, name, hidden: node.hidden, balance: a.balance }]
    })
    .sort((a, b) => collator.compare(a.name, b.name))
}

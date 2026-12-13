import type { AccountDto } from '@/api/generated/types'
import type { UiLanguage } from '@/i18n/locale'
import { buildTree, type Tree, type TreeNode } from '@/shell/tree'

/** What Add transaction (and `N`) does on Overview when no register was shown this session. */
export type OverviewFallback = { kind: 'register'; account: string } | { kind: 'add_account' }

/** Decision 4: first Asset in sidebar order (buildTree, showHidden false) that isn't hidden or a placeholder. */
export function overviewFallback(
  accounts: readonly AccountDto[],
  language: UiLanguage,
): OverviewFallback {
  // Expert grouping lists only Assets in the asset group, in the sidebar's sibling order.
  const tree: Tree = buildTree(accounts, { expert: true, showHidden: false, language })
  const roots = tree.groups.find((g) => g.group === 'asset')?.roots ?? []
  const first = (nodes: readonly TreeNode[]): string | null => {
    for (const n of nodes) {
      if (!n.placeholder && !n.hidden) return n.id
      const inner = first(n.childIds.map((id) => tree.byId.get(id)).filter((c) => c !== undefined))
      if (inner !== null) return inner
    }
    return null
  }
  const account = first(roots)
  return account === null ? { kind: 'add_account' } : { kind: 'register', account }
}

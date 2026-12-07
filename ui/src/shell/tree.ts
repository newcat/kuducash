import type { AccountClassDto, AccountDto, AccountKindDto } from '@/api/generated/types'
import type { UiLanguage } from '@/i18n/locale'

/** Sidebar groups (UX-APP-SHELL 3.1.2): three in plain mode, the five classes in expert mode. */
export type TreeGroup =
  'accounts' | 'categories' | 'other' | 'asset' | 'liability' | 'equity' | 'income' | 'expense'

export interface TreeNode {
  id: string
  name: string
  /** Names of the ancestors, joined with " › " (the view header's parent path). */
  path: string
  depth: number
  group: TreeGroup
  class: AccountClassDto
  kind: AccountKindDto
  /** The account number, which orders siblings first (FEAT-ACCOUNTS 3.1). */
  code: string | null
  placeholder: boolean
  hidden: boolean
  childIds: string[]
}

export interface TreeGroupNodes {
  group: TreeGroup
  roots: TreeNode[]
}

const PLAIN_GROUPS: TreeGroup[] = ['accounts', 'categories', 'other']
const EXPERT_GROUPS: TreeGroup[] = ['asset', 'liability', 'equity', 'income', 'expense']
const PLAIN_OF: Record<AccountClassDto, TreeGroup> = {
  asset: 'accounts',
  liability: 'accounts',
  income: 'categories',
  expense: 'categories',
  equity: 'other',
}

/** The group of an account, or null when the mode leaves it out of the tree. */
function groupOf(a: AccountDto, expert: boolean): TreeGroup | null {
  if (expert) return a.class
  // Opening balance accounts live in Settings as "Starting balances" (UX-APP-SHELL 3.1.2).
  if (a.class === 'equity' && a.kind !== 'other') return null
  return PLAIN_OF[a.class]
}

/**
 * The account tree for the sidebar. Siblings with an account number come first, by number
 * (numeric-aware), then the others by name in the UI language's collation (FEAT-ACCOUNTS 3.1,
 * NFR-I18N 8.1).
 */
export function buildTree(
  accounts: readonly AccountDto[],
  opts: { expert: boolean; showHidden: boolean; language: UiLanguage },
): { groups: TreeGroupNodes[]; byId: Map<string, TreeNode> } {
  const collator = new Intl.Collator(opts.language, { numeric: true, sensitivity: 'base' })
  const byAccountId = new Map(accounts.map((a) => [a.id, a]))
  const children = new Map<string | null, AccountDto[]>()
  for (const a of accounts) {
    // A parent missing from the list makes its child a root rather than losing it.
    const parent = a.parent !== null && byAccountId.has(a.parent) ? a.parent : null
    const list = children.get(parent) ?? []
    list.push(a)
    children.set(parent, list)
  }
  const hasCode = (a: AccountDto) => a.code !== null && a.code.trim() !== ''
  const order = (x: AccountDto, y: AccountDto): number => {
    if (hasCode(x) !== hasCode(y)) return hasCode(x) ? -1 : 1
    if (hasCode(x) && hasCode(y)) {
      const byCode = collator.compare(x.code ?? '', y.code ?? '')
      if (byCode !== 0) return byCode
    }
    return collator.compare(x.name, y.name)
  }
  for (const list of children.values()) list.sort(order)

  const byId = new Map<string, TreeNode>()
  // Hidden accounts take their subtree with them (DOM-ACCOUNT rule 12).
  const visit = (
    a: AccountDto,
    group: TreeGroup,
    depth: number,
    path: string[],
  ): TreeNode | null => {
    if (a.hidden && !opts.showHidden) return null
    const node: TreeNode = {
      id: a.id,
      name: a.name,
      path: path.join(' › '),
      depth,
      group,
      class: a.class,
      kind: a.kind,
      code: a.code,
      placeholder: a.placeholder,
      hidden: a.hidden,
      childIds: [],
    }
    byId.set(a.id, node)
    for (const c of children.get(a.id) ?? []) {
      const child = visit(c, group, depth + 1, [...path, a.name])
      if (child) node.childIds.push(child.id)
    }
    return node
  }

  const roots = new Map<TreeGroup, TreeNode[]>()
  for (const a of children.get(null) ?? []) {
    const group = groupOf(a, opts.expert)
    if (group === null) continue
    const node = visit(a, group, 0, [])
    if (node) roots.set(group, [...(roots.get(group) ?? []), node])
  }
  // Every group is shown, even empty, except Other, which only exists when it has accounts.
  const groups = (opts.expert ? EXPERT_GROUPS : PLAIN_GROUPS)
    .filter((g) => g !== 'other' || (roots.get(g)?.length ?? 0) > 0)
    .map((group) => ({ group, roots: roots.get(group) ?? [] }))
  return { groups, byId }
}

export type Tree = ReturnType<typeof buildTree>

/** The nodes a reader sees, in order: roots and the children of expanded nodes. */
export function flattenVisible(tree: Tree, expanded: ReadonlySet<string>): TreeNode[] {
  const out: TreeNode[] = []
  const walk = (n: TreeNode) => {
    out.push(n)
    if (!expanded.has(n.id)) return
    for (const id of n.childIds) {
      const child = tree.byId.get(id)
      if (child) walk(child)
    }
  }
  for (const g of tree.groups) for (const r of g.roots) walk(r)
  return out
}

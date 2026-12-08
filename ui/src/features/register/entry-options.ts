import type { AccountDto } from '@/api/generated/types'
import type { ComboOption } from '@/design-system/components/menu'
import type { UiLanguage } from '@/i18n/locale'
import type { MessageKey } from '@/i18n/msg'
import { buildTree, type TreeGroup, type TreeNode } from '@/shell/tree'
import type { Direction } from './entry-form'
import { fullName, type Translate } from './present'

const GROUP_KEY: Record<TreeGroup, MessageKey> = {
  accounts: 'shell.tree.group.accounts',
  categories: 'shell.tree.group.categories',
  other: 'shell.tree.group.other',
  asset: 'shell.tree.group.asset.expert',
  liability: 'shell.tree.group.liability.expert',
  equity: 'shell.tree.group.equity.expert',
  income: 'shell.tree.group.income.expert',
  expense: 'shell.tree.group.expense.expert',
}

/**
 * The Category / account field's options (FEAT-REGISTER 5.2.4): every non-placeholder
 * account except the register's own, with its path, in sidebar order. Plain mode lists
 * categories first. Hidden accounts appear only when typed for, marked as hidden.
 */
export function categoryOptions(
  accounts: readonly AccountDto[],
  opts: { self: ReadonlySet<string>; expert: boolean; language: UiLanguage; t: Translate },
): ComboOption<string>[] {
  const tree = buildTree(accounts, {
    expert: opts.expert,
    showHidden: true,
    language: opts.language,
  })
  const groups = opts.expert
    ? tree.groups
    : [...tree.groups].sort((a, b) => rank(a.group) - rank(b.group))
  const out: ComboOption<string>[] = []
  const walk = (n: TreeNode, group: string, hiddenAbove: boolean) => {
    const hidden = hiddenAbove || n.hidden
    if (!n.placeholder && !opts.self.has(n.id)) {
      out.push({
        value: n.id,
        label: n.path === '' ? n.name : `${n.path} › ${n.name}`,
        group,
        ...(hidden ? { untilTyped: true, hint: opts.t('register.entry.hidden') } : {}),
      })
    }
    for (const c of n.childIds) {
      const child = tree.byId.get(c)
      if (child) walk(child, group, hidden)
    }
  }
  for (const g of groups) {
    const label = opts.t(GROUP_KEY[g.group])
    for (const r of g.roots) walk(r, label, false)
  }
  return out
}

function rank(g: TreeGroup): number {
  return g === 'categories' ? 0 : g === 'accounts' ? 1 : 2
}

/** The scope's accounts a placeholder register's entry can be for (FEAT-REGISTER 8.2). */
export function scopeAccountOptions(
  accounts: readonly AccountDto[],
  scope: ReadonlySet<string>,
  byId: ReadonlyMap<string, AccountDto>,
): ComboOption<string>[] {
  return accounts
    .filter((a) => scope.has(a.id) && !a.placeholder)
    .map((a) => ({ value: a.id, label: fullName(a, byId) }))
}

/** A new entry's direction (FEAT-REGISTER 4.1, last column). */
export function defaultDirection(a: AccountDto): Direction {
  switch (a.class) {
    case 'asset':
      return 'minus'
    case 'liability':
      return a.kind === 'credit_card' ? 'minus' : 'plus'
    default:
      return 'plus'
  }
}

/**
 * The class of a category created inline (FEAT-REGISTER 5.7, M7b plan decision 14): money
 * leaving an account, or more spending in an expense register, is an expense.
 */
export function createCategoryClass(
  register: AccountDto,
  direction: Direction,
): 'expense' | 'income' {
  const account = register.class === 'asset' || register.class === 'liability'
  if (account) return direction === 'minus' ? 'expense' : 'income'
  return register.class === 'expense' && direction === 'plus' ? 'expense' : 'income'
}

/** The two ways a category field creates a category (FEAT-REGISTER 5.7). */
export type CreateCategory = 'inline' | 'dialog'

/**
 * The category field's actions: "Create category '{name}'" when the text matches no option,
 * and "Create category…" always, last (FEAT-REGISTER 5.7, M7b plan decision 14).
 */
export function categoryActions(
  query: string,
  options: readonly { label: string }[],
  t: (key: MessageKey, params?: Record<string, string>) => string,
): { id: CreateCategory; label: string }[] {
  const name = query.trim()
  const q = name.toLocaleLowerCase()
  const matches = options.some((o) => o.label.toLocaleLowerCase().includes(q))
  return [
    ...(name === '' || matches
      ? []
      : [{ id: 'inline' as const, label: t('register.entry.create_category', { name }) }]),
    { id: 'dialog' as const, label: t('register.entry.create_category_dialog') },
  ]
}

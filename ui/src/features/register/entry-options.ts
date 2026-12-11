import type { AccountDto } from '@/api/generated/types'
import { optionPath, type ComboOption } from '@/design-system/components/menu'
import type { UiLanguage } from '@/i18n/locale'
import type { MessageKey } from '@/i18n/msg'
import { buildTree, type TreeGroup } from '@/shell/tree'
import { treeComboOptions } from '@/shell/tree-options'
import type { Direction } from './entry-form'
import type { Translate } from './present'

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
 * account except the register's own, as tree options in sidebar order; placeholders and the
 * register's own account become headings when they have listed children. Plain mode lists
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
  return treeComboOptions(tree, (n) => !n.placeholder && !opts.self.has(n.id), {
    hiddenHint: opts.t('register.entry.hidden'),
    groupLabel: (g) => opts.t(GROUP_KEY[g]),
    groups: opts.expert
      ? tree.groups
      : [...tree.groups].sort((a, b) => rank(a.group) - rank(b.group)),
  })
}

function rank(g: TreeGroup): number {
  return g === 'categories' ? 0 : g === 'accounts' ? 1 : 2
}

/** The scope's accounts a placeholder register's entry can be for (FEAT-REGISTER 8.2). */
export function scopeAccountOptions(
  accounts: readonly AccountDto[],
  scope: ReadonlySet<string>,
  language: UiLanguage,
): ComboOption<string>[] {
  const tree = buildTree(accounts, { expert: false, showHidden: true, language })
  return treeComboOptions(tree, (n) => scope.has(n.id) && !n.placeholder, {
    hiddenHint: null,
  })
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
  options: readonly { label: string; path?: string; heading?: boolean }[],
  t: (key: MessageKey, params?: Record<string, string>) => string,
): { id: CreateCategory; label: string }[] {
  const name = query.trim()
  const q = name.toLocaleLowerCase()
  // "Nothing matches" means the list shows no option: headings aren't listed while typing,
  // and a tree option matches by its path too (UX-DESIGN-SYSTEM 11).
  const matches = options.some((o) => !o.heading && optionPath(o).toLocaleLowerCase().includes(q))
  return [
    ...(name === '' || matches
      ? []
      : [{ id: 'inline' as const, label: t('register.entry.create_category', { name }) }]),
    { id: 'dialog' as const, label: t('register.entry.create_category_dialog') },
  ]
}

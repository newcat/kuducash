import Decimal from 'decimal.js'
import type { AccountDto, DecimalText, RegisterEntryDto, RowStatusDto } from '@/api/generated/types'
import type { MessageKey } from '@/i18n/msg'
import { typeOf } from '@/features/accounts/account-types'

/** The i18n `t`, as the presentation helpers need it. */
export type Translate = (key: MessageKey, named?: Record<string, unknown>) => string

/** The direction labels of an account's register (FEAT-REGISTER 4.1). */
export function directionsFor(a: AccountDto): { plus: MessageKey; minus: MessageKey } {
  switch (a.class) {
    case 'expense':
      return { plus: 'register.direction.spent', minus: 'register.direction.refund' }
    case 'income':
      return { plus: 'register.direction.received', minus: 'register.direction.returned' }
    case 'equity':
      return { plus: 'register.direction.increase', minus: 'register.direction.decrease' }
    case 'asset':
      return { plus: 'direction.asset.plus', minus: 'direction.asset.minus' }
    case 'liability': {
      const d = typeOf(a.class, a.kind)?.directions === 'credit_card' ? 'credit_card' : 'debt'
      return { plus: `direction.${d}.plus`, minus: `direction.${d}.minus` }
    }
  }
}

/** Money in is tinted only in Asset and Liability registers (FEAT-REGISTER 4.3). */
export function amountTone(a: AccountDto, amount: DecimalText): 'positive' | 'text' {
  const accounts = a.class === 'asset' || a.class === 'liability'
  return accounts && new Decimal(amount).gt(0) ? 'positive' : 'text'
}

function ancestors(a: AccountDto, accounts: ReadonlyMap<string, AccountDto>): string[] {
  const names: string[] = []
  for (let p = a.parent; p !== null;) {
    const parent = accounts.get(p)
    if (!parent) break
    names.unshift(parent.name)
    p = parent.parent
  }
  return names
}

/** An account's name with its parents, joined with " › ". */
export function fullName(a: AccountDto, accounts: ReadonlyMap<string, AccountDto>): string {
  return [...ancestors(a, accounts), a.name].join(' › ')
}

const isCategory = (a: AccountDto | undefined) => a?.class === 'income' || a?.class === 'expense'

/**
 * The Category (Transfer) cell (FEAT-REGISTER 3.1, 3.2; M7a plan decision 14): the
 * accounts of the transaction's splits outside the register's scope.
 */
export function categoryCell(
  entry: RegisterEntryDto,
  scope: ReadonlySet<string>,
  accounts: ReadonlyMap<string, AccountDto>,
  expert: boolean,
  t: Translate,
): { text: string; tooltip: string | null } {
  const others = [
    ...new Set(entry.transaction.splits.map((s) => s.account).filter((id) => !scope.has(id))),
  ]
  if (others.length === 0) return { text: t('register.category.within'), tooltip: null }
  if (others.length === 1) {
    const other = accounts.get(others[0] as string)
    if (!other) return { text: '', tooltip: null }
    if (expert) return { text: fullName(other, accounts), tooltip: null }
    if (other.kind === 'opening_balance') {
      return { text: t('register.category.starting_balance'), tooltip: null }
    }
    return { text: other.name, tooltip: other.parent === null ? null : fullName(other, accounts) }
  }
  if (expert) return { text: t('register.category.split_transaction.expert'), tooltip: null }
  const key = others.every((id) => isCategory(accounts.get(id)))
    ? 'register.category.several_categories'
    : 'register.category.several_accounts'
  return { text: t(key, { count: others.length }), tooltip: null }
}

/** A row's reconcile icon and its accessible name (FEAT-REGISTER 2.6). */
export function statusIcon(s: RowStatusDto): { icon: 'check' | 'lock' | null; label: MessageKey } {
  switch (s) {
    case 'not_reconciled':
      return { icon: null, label: 'register.status.not_reconciled' }
    case 'cleared':
      return { icon: 'check', label: 'register.status.cleared' }
    case 'reconciled':
      return { icon: 'lock', label: 'register.status.reconciled' }
  }
}

export type ColumnId =
  | 'date'
  | 'number'
  | 'description'
  | 'account'
  | 'category'
  | 'status'
  | 'amount'
  | 'debit'
  | 'credit'
  | 'shares'
  | 'price'
  | 'value'
  | 'balance'
  | 'held'

/** The register's columns (FEAT-REGISTER 3.1–3.3, 8.1, 8.3). */
export function registerColumns(opts: {
  expert: boolean
  security: boolean
  category: boolean
  numbers: boolean
  subaccounts: boolean
  mixed: boolean
}): ColumnId[] {
  const cols: ColumnId[] = ['date']
  if (opts.numbers && !opts.security) cols.push('number')
  cols.push('description')
  if (opts.subaccounts) cols.push('account')
  cols.push('category')
  if (opts.security) {
    cols.push('shares', 'price')
    cols.push(...(opts.expert ? (['debit', 'credit'] as const) : (['value'] as const)))
    if (!opts.mixed) cols.push('held')
    return cols
  }
  if (!opts.category) cols.push('status')
  cols.push(...(opts.expert ? (['debit', 'credit'] as const) : (['amount'] as const)))
  if (!opts.mixed) cols.push('balance')
  return cols
}

/** The one scope account a row has splits in, or `null` when it has several (decision 10). */
export function rowAccount(entry: RegisterEntryDto, scope: ReadonlySet<string>): string | null {
  const inScope = new Set(
    entry.transaction.splits.map((s) => s.account).filter((id) => scope.has(id)),
  )
  return inScope.size === 1 ? ([...inScope][0] as string) : null
}

import {
  ArrowDownLeft,
  ArrowUpRight,
  ChartLine,
  CircleDashed,
  CircleDot,
  CreditCard,
  HandCoins,
  Landmark,
  Scale,
  Tag,
  Wallet,
} from '@lucide/vue'
import Decimal from 'decimal.js'
import type { Component } from 'vue'
import type { AccountClassDto, AccountKindDto, DecimalText } from '@/api/generated/types'

/** Which direction labels an account shows (FEAT-REGISTER 4.1). */
export type Directions = 'asset' | 'credit_card' | 'debt'
/** `plus` and `minus` are the two sides of FEAT-REGISTER 4.1's table. */
export type Direction = 'plus' | 'minus'

/** A Lucide icon with its kebab-case name (the `data-icon` the tree renders). */
export interface NamedIcon {
  name: string
  icon: Component
}

/** One plain-mode Type of FEAT-ACCOUNTS 1.1. */
export interface AccountType {
  /** Catalog key under `account_type.` */
  key: string
  class: AccountClassDto
  kind: AccountKindDto
  icon: NamedIcon
  group: 'accounts' | 'categories'
  /** Direction labels; categories have none. */
  directions: Directions | null
}

/** An Accounts-group type: Asset or Liability, with direction labels. */
export type AssetDebtType = AccountType & {
  class: Extract<AccountClassDto, 'asset' | 'liability'>
  directions: Directions
}

const icon = (name: string, c: Component): NamedIcon => ({ name, icon: c })

const BANK: AssetDebtType = {
  key: 'bank',
  class: 'asset',
  kind: 'bank',
  icon: icon('landmark', Landmark),
  group: 'accounts',
  directions: 'asset',
}

const asset = (key: string, kind: AccountKindDto, i: NamedIcon): AssetDebtType => ({
  key,
  class: 'asset',
  kind,
  icon: i,
  group: 'accounts',
  directions: 'asset',
})
const debt = (
  key: string,
  kind: AccountKindDto,
  i: NamedIcon,
  directions: Directions,
): AssetDebtType => ({ key, class: 'liability', kind, icon: i, group: 'accounts', directions })

/** The Accounts-group types of FEAT-ACCOUNTS 1.1, in order (the setup flow's list). */
export const ASSET_DEBT_TYPES: readonly AssetDebtType[] = [
  BANK,
  asset('cash', 'cash', icon('wallet', Wallet)),
  asset('investment', 'investment', icon('chart-line', ChartLine)),
  asset('receivable', 'receivable', icon('arrow-down-left', ArrowDownLeft)),
  asset('other_asset', 'other', icon('circle-dot', CircleDot)),
  debt('credit_card', 'credit_card', icon('credit-card', CreditCard), 'credit_card'),
  debt('loan', 'loan', icon('hand-coins', HandCoins), 'debt'),
  debt('payable', 'payable', icon('arrow-up-right', ArrowUpRight), 'debt'),
  debt('other_debt', 'other', icon('circle-dashed', CircleDashed), 'debt'),
]

const TAG = icon('tag', Tag)

/** All eleven types of FEAT-ACCOUNTS 1.1, in order. */
export const ACCOUNT_TYPES: readonly AccountType[] = [
  ...ASSET_DEBT_TYPES,
  {
    key: 'spending',
    class: 'expense',
    kind: 'category',
    icon: TAG,
    group: 'categories',
    directions: null,
  },
  {
    key: 'income',
    class: 'income',
    kind: 'category',
    icon: TAG,
    group: 'categories',
    directions: null,
  },
]

/** Equity has no type and no icon in the spec (M6b plan, decision 10). */
const EQUITY_ICON = icon('scale', Scale)

/** The Accounts-group type with `key`; Bank account for an unknown key. */
export function accountType(key: string): AssetDebtType {
  return ASSET_DEBT_TYPES.find((a) => a.key === key) ?? BANK
}

/** The plain-mode type of a class and kind; null for Equity. */
export function typeOf(cls: AccountClassDto, kind: AccountKindDto): AccountType | null {
  return ACCOUNT_TYPES.find((a) => a.class === cls && a.kind === kind) ?? null
}

/** The icon of an account (FEAT-ACCOUNTS 1.1). */
export function iconFor(a: { class: AccountClassDto; kind: AccountKindDto }): NamedIcon {
  return typeOf(a.class, a.kind)?.icon ?? EQUITY_ICON
}

/** A starting balance's default direction: Money in for assets, Charge or Borrowed for debts (FEAT-ACCOUNTS 4.1). */
export function defaultDirection(type: AssetDebtType): Direction {
  return type.directions === 'asset' ? 'plus' : 'minus'
}

/**
 * A typed sign, as FEAT-REGISTER 4.1 §3 has it for the direction labels FEAT-ACCOUNTS 4.1
 * uses: a minus picks the `minus` option and the amount keeps its magnitude. (A leading `+`
 * never reaches the model: the amount field drops it when it parses.)
 */
export function applyTypedSign(
  amount: DecimalText | null,
  direction: Direction,
): { amount: DecimalText | null; direction: Direction } {
  if (amount?.startsWith('-')) return { amount: amount.slice(1), direction: 'minus' }
  return { amount, direction }
}

/**
 * The starting balance in plain sign, which is the raw split amount (plan decision 4):
 * the `minus` side negates it. Exact decimal strings only; empty or zero means none.
 */
export function toStartingBalance(
  amount: DecimalText | null,
  direction: Direction,
): DecimalText | null {
  if (amount === null) return null
  if (new Decimal(amount).isZero()) return null
  // Only the sign changes, so the scale the user typed is kept ("312.40", not "312.4").
  const typed = applyTypedSign(amount, direction)
  const abs = typed.amount ?? ''
  return typed.direction === 'minus' ? `-${abs}` : abs
}

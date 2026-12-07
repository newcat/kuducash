import {
  ArrowDownLeft,
  ArrowUpRight,
  ChartLine,
  CircleDashed,
  CircleDot,
  CreditCard,
  HandCoins,
  Landmark,
  Wallet,
} from '@lucide/vue'
import Decimal from 'decimal.js'
import type { Component } from 'vue'
import type { AccountClassDto, AccountKindDto, DecimalText } from '@/api/generated/types'

/** Which direction labels an account shows (FEAT-REGISTER 4.1). */
export type Directions = 'asset' | 'credit_card' | 'debt'
/** `plus` and `minus` are the two sides of FEAT-REGISTER 4.1's table. */
export type Direction = 'plus' | 'minus'

export interface AccountType {
  /** Catalog key under `account_type.` */
  key: string
  class: Extract<AccountClassDto, 'asset' | 'liability'>
  kind: AccountKindDto
  icon: Component
  directions: Directions
}

const BANK: AccountType = {
  key: 'bank',
  class: 'asset',
  kind: 'bank',
  icon: Landmark,
  directions: 'asset',
}

/** The Accounts-group types of FEAT-ACCOUNTS 1.1, in order. */
export const ACCOUNT_TYPES: readonly AccountType[] = [
  BANK,
  { key: 'cash', class: 'asset', kind: 'cash', icon: Wallet, directions: 'asset' },
  { key: 'investment', class: 'asset', kind: 'investment', icon: ChartLine, directions: 'asset' },
  {
    key: 'receivable',
    class: 'asset',
    kind: 'receivable',
    icon: ArrowDownLeft,
    directions: 'asset',
  },
  { key: 'other_asset', class: 'asset', kind: 'other', icon: CircleDot, directions: 'asset' },
  {
    key: 'credit_card',
    class: 'liability',
    kind: 'credit_card',
    icon: CreditCard,
    directions: 'credit_card',
  },
  { key: 'loan', class: 'liability', kind: 'loan', icon: HandCoins, directions: 'debt' },
  { key: 'payable', class: 'liability', kind: 'payable', icon: ArrowUpRight, directions: 'debt' },
  { key: 'other_debt', class: 'liability', kind: 'other', icon: CircleDashed, directions: 'debt' },
]

/** The type with `key`; Bank account for an unknown key. */
export function accountType(key: string): AccountType {
  return ACCOUNT_TYPES.find((a) => a.key === key) ?? BANK
}

/** A starting balance's default direction: Money in for assets, Charge or Borrowed for debts (FEAT-ACCOUNTS 4.1). */
export function defaultDirection(type: AccountType): Direction {
  return type.directions === 'asset' ? 'plus' : 'minus'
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
  const abs = amount.replace(/^[-+]/, '')
  return direction === 'minus' ? `-${abs}` : abs
}

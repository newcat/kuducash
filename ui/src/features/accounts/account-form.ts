import type {
  AccountClassDto,
  AccountDraftDto,
  AccountDto,
  AccountKindDto,
  CommodityChoiceDto,
  CommodityDto,
  DateText,
  DecimalText,
  StartingBalanceDto,
  StartingBalanceLabelsDto,
} from '@/api/generated/types'
import { localToday } from '@/api/queries'
import type { ComboOption } from '@/design-system/components/menu'
import {
  ACCOUNT_TYPES,
  accountType,
  toStartingBalance,
  typeOf,
  type AccountType,
  type Direction,
} from './account-types'

/** The Add / Edit account dialog's fields (FEAT-ACCOUNTS 2.1). */
export interface AccountForm {
  name: string
  /** The plain-mode type; null for Equity, which has no plain type. */
  typeKey: string | null
  cls: AccountClassDto
  kind: AccountKindDto
  parent: string | null
  currency: CommodityChoiceDto
  startingAmount: DecimalText | null
  direction: Direction
  asOf: DateText
  placeholder: boolean
  code: string
  description: string
  notes: string
  /** The account number a bank statement names (FEAT-IMPORT-BANK 3.1); expert only. */
  statementRef: string
  /** "Forget layout" was chosen: Save drops the account's saved CSV layout (FEAT-IMPORT-CSV 5.3). */
  forgetCsvLayout: boolean
  hidden: boolean
}

/** Kinds per class (DOM-ACCOUNT rule 2) without `opening_balance`, which KuduCash reserves (§1.2). */
export const KINDS: Record<AccountClassDto, readonly AccountKindDto[]> = {
  asset: ['bank', 'cash', 'investment', 'receivable', 'other'],
  liability: ['credit_card', 'loan', 'payable', 'other'],
  equity: ['other'],
  income: ['category'],
  expense: ['category'],
}
export const CLASSES: readonly AccountClassDto[] = [
  'asset',
  'liability',
  'equity',
  'income',
  'expense',
]

/** Kinds that may hold a security (DOM-ACCOUNT rule 3). */
export const allowsSecurity = (kind: AccountKindDto): boolean =>
  kind === 'investment' || kind === 'other'

/** The Currency field's value for a choice: `e:<id>` for the book's own, `c:<code>` for ISO. */
export const currencyValue = (c: CommodityChoiceDto): string =>
  c.kind === 'existing' ? `e:${c.id}` : `c:${c.code}`

/** The choice a Currency field value stands for (the inverse of `currencyValue`). */
export const currencyChoice = (v: string): CommodityChoiceDto =>
  v.startsWith('e:') ? { kind: 'existing', id: v.slice(2) } : { kind: 'currency', code: v.slice(2) }

/**
 * The Currency field's options: the book's currencies, its securities where the kind allows
 * them (DOM-ACCOUNT rule 3), and, when creating, every other ISO currency (`iso`, by code).
 */
export function currencyChoices(o: {
  mode: 'create' | 'edit'
  kind: AccountKindDto
  commodities: readonly CommodityDto[]
  iso: readonly ComboOption<string>[]
}): ComboOption<string>[] {
  const own = o.commodities.filter((c) => c.is_currency || allowsSecurity(o.kind))
  const existing = own.map((c) => ({
    value: currencyValue({ kind: 'existing', id: c.id }),
    label: `${c.symbol} — ${c.name}`,
    ...(c.is_currency ? {} : { hint: c.namespace }),
  }))
  if (o.mode === 'edit') return existing
  const ownCodes = new Set(o.commodities.filter((c) => c.is_currency).map((c) => c.symbol))
  const iso = o.iso
    .filter((i) => !ownCodes.has(i.value))
    .map((i) => ({ ...i, value: currencyValue({ kind: 'currency', code: i.value }) }))
  return [...existing, ...iso]
}

/**
 * Whether the form offers a starting balance (§4): only when creating an Asset or Liability in
 * a currency, not in a security (plan decision 2).
 */
export function showsStartingBalance(
  mode: 'create' | 'edit',
  f: Pick<AccountForm, 'cls' | 'currency'>,
  commodities: readonly CommodityDto[],
): boolean {
  if (mode !== 'create' || (f.cls !== 'asset' && f.cls !== 'liability')) return false
  const c = f.currency
  return c.kind === 'currency' || commodities.find((x) => x.id === c.id)?.is_currency === true
}

/**
 * The currency of a new account once it is put inside `parent` (FEAT-ACCOUNTS 2.1): a chosen
 * security stays, a currency gives way to the parent's commodity (FEAT-COMMODITIES 2.7).
 */
export function currencyAfterParent(
  current: CommodityChoiceDto,
  parent: AccountDto,
  commodities: readonly CommodityDto[],
): CommodityChoiceDto {
  const security =
    current.kind === 'existing' &&
    commodities.find((c) => c.id === current.id)?.is_currency === false
  return security ? current : { kind: 'existing', id: parent.commodity }
}

const directionFor = (cls: AccountClassDto, kind: AccountKindDto): Direction => {
  const t = typeOf(cls, kind)
  return t && t.directions !== null && t.directions !== 'asset' ? 'minus' : 'plus'
}

export function initialForm(opts: {
  mode: 'create' | 'edit'
  account?: AccountDto
  parent?: AccountDto
  category?: boolean
  /** Create: the security the account is for (FEAT-COMMODITIES 3.4). */
  security?: string
  defaultCurrency: string
}): AccountForm {
  const a = opts.account
  if (opts.mode === 'edit' && a) {
    return {
      name: a.name,
      typeKey: typeOf(a.class, a.kind)?.key ?? null,
      cls: a.class,
      kind: a.kind,
      parent: a.parent,
      currency: { kind: 'existing', id: a.commodity },
      startingAmount: null,
      direction: directionFor(a.class, a.kind),
      asOf: localToday(),
      placeholder: a.placeholder,
      code: a.code ?? '',
      description: a.description ?? '',
      notes: a.notes ?? '',
      statementRef: a.statement_ref ?? '',
      forgetCsvLayout: false,
      hidden: a.hidden,
    }
  }
  const p = opts.parent
  // A new account takes the parent's class; its first plain type, or the class's first kind.
  const type: AccountType | null = opts.security
    ? accountType('investment')
    : p
      ? (typesFor(p, false)[0] ?? null)
      : opts.category
        ? (ACCOUNT_TYPES.find((t) => t.key === 'spending') ?? null)
        : accountType('bank')
  const cls = p?.class ?? type?.class ?? 'asset'
  const kind = type?.kind ?? KINDS[cls][0] ?? 'other'
  return {
    name: '',
    typeKey: type?.key ?? null,
    cls,
    kind,
    parent: p?.id ?? null,
    currency: { kind: 'existing', id: opts.security ?? p?.commodity ?? opts.defaultCurrency },
    startingAmount: null,
    direction: directionFor(cls, kind),
    asOf: localToday(),
    placeholder: false,
    code: '',
    description: '',
    notes: '',
    statementRef: '',
    forgetCsvLayout: false,
    hidden: false,
  }
}

/** Plain types that may go inside `parent` (§2.2): those of its class, or all at the top level. */
export function typesFor(parent: AccountDto | null, _expert: boolean): AccountType[] {
  return parent ? ACCOUNT_TYPES.filter((t) => t.class === parent.class) : [...ACCOUNT_TYPES]
}

/**
 * Sets class and kind. A parent of another class is reset to the top level without asking
 * (§2.2, AC5); `parentReset` tells the dialog to show its hint.
 */
export function chooseClassKind(
  f: AccountForm,
  cls: AccountClassDto,
  kind: AccountKindDto,
  accounts: readonly AccountDto[],
): { form: AccountForm; parentReset: boolean } {
  const parent = f.parent === null ? null : (accounts.find((a) => a.id === f.parent) ?? null)
  const parentReset = parent !== null && parent.class !== cls
  return {
    form: {
      ...f,
      cls,
      kind,
      typeKey: typeOf(cls, kind)?.key ?? null,
      parent: parentReset ? null : f.parent,
      direction: directionFor(cls, kind),
    },
    parentReset,
  }
}

export function chooseType(
  f: AccountForm,
  type: AccountType,
  accounts: readonly AccountDto[],
): { form: AccountForm; parentReset: boolean } {
  return chooseClassKind(f, type.class, type.kind, accounts)
}

const text = (s: string): string | null => (s.trim() === '' ? null : s.trim())

export function toDraft(f: AccountForm): AccountDraftDto {
  return {
    name: f.name.trim(),
    class: f.cls,
    kind: f.kind,
    commodity: f.currency,
    parent: f.parent,
    placeholder: f.placeholder,
    hidden: f.hidden,
    code: text(f.code),
    description: text(f.description),
    notes: text(f.notes),
    statement_ref: text(f.statementRef),
  }
}

/** The starting balance to send, or null for none (§4.3). Only Asset and Liability have one. */
export function toStartingBalanceDto(
  f: AccountForm,
  labels: StartingBalanceLabelsDto,
): StartingBalanceDto | null {
  if (f.cls !== 'asset' && f.cls !== 'liability') return null
  const amount = toStartingBalance(f.startingAmount, f.direction)
  return amount === null ? null : { amount, as_of: f.asOf, labels }
}

/** The edited account for `update_account`; the commodity is always one the book has. */
export function toUpdated(f: AccountForm, account: AccountDto): AccountDto {
  const d = toDraft(f)
  return {
    ...account,
    name: d.name,
    class: d.class,
    kind: f.kind,
    commodity: f.currency.kind === 'existing' ? f.currency.id : account.commodity,
    parent: d.parent,
    placeholder: d.placeholder,
    hidden: d.hidden,
    code: d.code,
    description: d.description,
    notes: d.notes,
    statement_ref: d.statement_ref,
    forget_csv_layout: f.forgetCsvLayout,
  }
}

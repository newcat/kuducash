/**
 * Field-by-field changes of one entity (FEAT-HISTORY 5.3–5.5, plan decision 9). This is
 * presentation: values are compared as strings, and no amount is computed.
 */
import type {
  AccountDto,
  BookMetaDto,
  BookSettingsDto,
  ChangeViewDto,
  CommodityDto,
  DateText,
  DecimalText,
  DeletedRefDto,
  EntityStateDto,
  PriceDto,
  ShownLineDto,
  SplitDto,
  StatementDto,
  TimestampText,
  TransactionDto,
} from '@/api/generated/types'
import { typeOf } from '@/features/accounts/account-types'
import { directionsFor, fullName } from '@/features/register/present'
import { NO_EXCHANGE } from '@/features/securities/security-form'
import type { FormatContext, Translate } from '@/i18n/context'
import { commodityView } from '@/i18n/format/commodity'
import { formatDate, formatTimestamp } from '@/i18n/format/date'
import { absolute, formatMoney } from '@/i18n/format/money'
import type { MessageKey } from '@/i18n/msg'

export interface DiffContext {
  accounts: ReadonlyMap<string, AccountDto>
  commodities: ReadonlyMap<string, CommodityDto>
  /** Items that no longer exist, by their last recorded name. */
  deleted: readonly DeletedRefDto[]
  expert: boolean
}

export type FieldValue =
  | { kind: 'text'; text: string }
  | { kind: 'key'; key: MessageKey; params?: Record<string, string> }
  | { kind: 'date'; date: DateText }
  | { kind: 'timestamp'; at: TimestampText }
  | { kind: 'account'; name: string; deleted: boolean }
  /** An unsigned amount with its direction ("Spent") before or its side ("Debit") after. */
  | {
      kind: 'money'
      value: DecimalText
      commodity: CommodityDto | null
      prefix?: MessageKey
      suffix?: MessageKey
    }
  | { kind: 'price'; value: DecimalText; commodity: string; currency: CommodityDto | null }
  | { kind: 'statement'; date: DateText; balance: DecimalText; commodity: CommodityDto | null }

export interface FieldRow {
  label: MessageKey
  before: FieldValue | null
  after: FieldValue | null
}

export interface LineRow {
  status: 'added' | 'removed' | 'changed'
  /** The line's account now, or before it was removed. */
  account: FieldValue
  fields: FieldRow[]
}

export interface FieldDiff {
  kind: 'created' | 'deleted' | 'changed'
  fields: FieldRow[]
  lines: LineRow[]
}

type Fields = [MessageKey, FieldValue | null][]

const text = (s: string | null | undefined): FieldValue | null =>
  s ? { kind: 'text', text: s } : null
const yesNo = (b: boolean): FieldValue => ({
  kind: 'key',
  key: b ? 'history.value.yes' : 'history.value.no',
})

/**
 * The direction ("Spent") follows the account: when the line's account changed, that is its
 * own row, and only a change of the amount itself makes another. On the same account a
 * changed direction is a changed amount (Spent → Refund).
 */
function comparable(v: FieldValue | null, accountChanged: boolean): FieldValue | null {
  if (!accountChanged || v?.kind !== 'money' || !v.prefix) return v
  const { prefix: _, ...rest } = v
  return rest
}

const json = (v: FieldValue | null) => JSON.stringify(v)

/** Rows for the fields: one side for a creation or deletion, the differing ones for a change. */
function compare(before: Fields | null, after: Fields | null): FieldRow[] {
  const rows: FieldRow[] = []
  const labels = (after ?? before ?? []).map(([label]) => label)
  const value = (fields: Fields | null, label: MessageKey) =>
    fields?.find(([l]) => l === label)?.[1] ?? null
  const accountLabel: MessageKey = 'history.field.line_account'
  const accountChanged = json(value(before, accountLabel)) !== json(value(after, accountLabel))
  for (const label of labels) {
    const b = value(before, label)
    const a = value(after, label)
    const differs = json(comparable(b, accountChanged)) !== json(comparable(a, accountChanged))
    if (before && after ? differs : (a ?? b) !== null) rows.push({ label, before: b, after: a })
  }
  return rows
}

function accountRef(id: string | null, ctx: DiffContext): FieldValue {
  if (id === null) return { kind: 'key', key: 'history.value.top_level' }
  const a = ctx.accounts.get(id)
  if (a) return { kind: 'account', name: fullName(a, ctx.accounts), deleted: false }
  const d = ctx.deleted.find((r) => r.entity.kind === 'account' && r.entity.id === id)
  return { kind: 'account', name: d?.name ?? id, deleted: true }
}

function commodityRef(id: string, ctx: DiffContext): FieldValue {
  const c = ctx.commodities.get(id)
  if (c) return { kind: 'text', text: c.symbol }
  const d = ctx.deleted.find((r) => r.entity.kind === 'commodity' && r.entity.id === id)
  return { kind: 'account', name: d?.name ?? id, deleted: true }
}

function statement(s: StatementDto | null, a: AccountDto, ctx: DiffContext): FieldValue | null {
  return s
    ? {
        kind: 'statement',
        date: s.date,
        balance: s.ending_balance,
        commodity: ctx.commodities.get(a.commodity) ?? null,
      }
    : null
}

const STATUS: Record<SplitDto['reconcile']['kind'], MessageKey | null> = {
  not_reconciled: null,
  cleared: 'history.status.cleared',
  reconciled: 'history.status.reconciled',
}

function side(value: DecimalText): MessageKey {
  return value.startsWith('-') ? 'history.value.credit.expert' : 'history.value.debit.expert'
}

function lineFields(
  s: SplitDto,
  t: TransactionDto,
  shown: readonly ShownLineDto[],
  ctx: DiffContext,
): Fields {
  // A deleted account comes with its last recorded state.
  const account =
    ctx.accounts.get(s.account) ??
    ctx.deleted.find((r) => r.entity.kind === 'account' && r.entity.id === s.account)?.account ??
    undefined
  const commodity =
    ctx.commodities.get(account?.commodity ?? t.currency) ?? ctx.commodities.get(t.currency) ?? null
  const currency = ctx.commodities.get(t.currency) ?? null
  const status = STATUS[s.reconcile.kind]
  const fields: Fields = [['history.field.line_account', accountRef(s.account, ctx)]]
  if (ctx.expert) {
    fields.push([
      'history.field.value.expert',
      { kind: 'money', value: absolute(s.value), commodity: currency, suffix: side(s.value) },
    ])
    if (s.amount !== s.value || commodity?.id !== currency?.id)
      fields.push([
        'history.field.amount',
        { kind: 'money', value: absolute(s.amount), commodity, suffix: side(s.amount) },
      ])
  } else {
    const amount = shown.find((l) => l.split === s.id)?.amount ?? s.amount
    const directions = account ? directionsFor(account) : null
    const prefix = directions
      ? amount.startsWith('-')
        ? directions.minus
        : directions.plus
      : undefined
    fields.push([
      'history.field.amount',
      { kind: 'money', value: absolute(amount), commodity, ...(prefix ? { prefix } : {}) },
    ])
  }
  fields.push(['history.field.memo', text(s.memo)])
  if (ctx.expert) fields.push(['history.field.bank_ref', text(s.bank_ref)])
  fields.push(['history.field.status', status ? { kind: 'key', key: status } : null])
  if (ctx.expert)
    fields.push([
      'history.field.reconciled_on.expert',
      s.reconcile.kind === 'reconciled' ? { kind: 'date', date: s.reconcile.on } : null,
    ])
  return fields
}

function transactionFields(t: TransactionDto, ctx: DiffContext, withCurrency: boolean): Fields {
  const fields: Fields = [
    ['history.field.date', { kind: 'date', date: t.post_date }],
    ['history.field.description', text(t.description)],
    ['history.field.number', text(t.number)],
    ['history.field.notes', text(t.notes)],
  ]
  if (withCurrency) fields.push(['history.field.currency', commodityRef(t.currency, ctx)])
  fields.push(['history.field.voided', t.void ? yesNo(true) : null])
  fields.push(['history.field.void_reason', text(t.void?.reason)])
  if (ctx.expert)
    fields.push(['history.field.entered_at.expert', { kind: 'timestamp', at: t.entered_at }])
  return fields
}

function transactionDiff(
  before: TransactionDto | null,
  after: TransactionDto | null,
  change: ChangeViewDto,
  ctx: DiffContext,
): Pick<FieldDiff, 'fields' | 'lines'> {
  const withCurrency =
    ctx.expert || (before !== null && after !== null && before.currency !== after.currency)
  const fieldsOf = (t: TransactionDto | null) =>
    t ? transactionFields(t, ctx, withCurrency) : null
  const fb = fieldsOf(before)
  const fa = fieldsOf(after)
  // Voided appears as No → Yes when a change voids or restores the transaction.
  if (fb && fa) {
    for (const f of [fb, fa]) {
      const voided = f.find(([l]) => l === 'history.field.voided')
      if (voided && voided[1] === null) voided[1] = yesNo(false)
    }
  }
  const lines: LineRow[] = []
  const beforeSplits = before?.splits ?? []
  const afterSplits = after?.splits ?? []
  for (const s of afterSplits) {
    const old = beforeSplits.find((b) => b.id === s.id)
    const a = lineFields(s, after as TransactionDto, change.after_shown, ctx)
    const b = old ? lineFields(old, before as TransactionDto, change.before_shown, ctx) : null
    const status = old ? 'changed' : 'added'
    const fields = compare(b, a)
    if (fields.length > 0) lines.push({ status, account: accountRef(s.account, ctx), fields })
  }
  for (const s of beforeSplits) {
    if (afterSplits.some((a) => a.id === s.id)) continue
    const b = lineFields(s, before as TransactionDto, change.before_shown, ctx)
    lines.push({ status: 'removed', account: accountRef(s.account, ctx), fields: compare(b, null) })
  }
  // In a creation or deletion the account names the line; it isn't repeated as a field.
  if (!before || !after)
    for (const l of lines)
      l.fields = l.fields.filter((f) => f.label !== 'history.field.line_account')
  return { fields: compare(fb, fa), lines }
}

function accountFields(a: AccountDto, ctx: DiffContext): Fields {
  const type = typeOf(a.class, a.kind)
  return [
    ['history.field.name', text(a.name)],
    [
      'history.field.type',
      type ? { kind: 'key', key: `account_type.${type.key}` as MessageKey } : null,
    ],
    ['history.field.currency', commodityRef(a.commodity, ctx)],
    ['history.field.parent', accountRef(a.parent, ctx)],
    ['history.field.code', text(a.code)],
    ['history.field.description', text(a.description)],
    ['history.field.notes', text(a.notes)],
    ['history.field.statement_ref', ctx.expert ? text(a.statement_ref) : null],
    [
      'history.field.csv_layout',
      ctx.expert && a.csv_layout_saved ? { kind: 'key', key: 'history.value.csv_saved' } : null,
    ],
    ['history.field.hidden', yesNo(a.hidden)],
    [ctx.expert ? 'history.field.placeholder.expert' : 'history.field.group', yesNo(a.placeholder)],
    ['history.field.last_statement', statement(a.last_statement, a, ctx)],
    ['history.field.pending_statement', statement(a.pending_statement, a, ctx)],
  ]
}

function priceFields(p: PriceDto, ctx: DiffContext): Fields {
  const commodity = commodityRef(p.commodity, ctx)
  const fields: Fields = [
    ['history.field.date', { kind: 'date', date: p.date }],
    [
      'history.field.price',
      {
        kind: 'price',
        value: p.value,
        commodity:
          commodity.kind === 'text' ? commodity.text : (commodity as { name: string }).name,
        currency: ctx.commodities.get(p.currency) ?? null,
      },
    ],
  ]
  if (ctx.expert)
    fields.push([
      'history.field.source.expert',
      { kind: 'key', key: `history.value.source.${p.source}` as MessageKey },
    ])
  return fields
}

/** A security without an exchange shows "—" in a change; elsewhere the field is left out. */
function exchange(namespace: string, changed: boolean): FieldValue | null {
  if (namespace !== NO_EXCHANGE) return text(namespace)
  return changed ? text('—') : null
}

/** A currency shows only its symbol and decimal places. */
function commodityFields(c: CommodityDto, changed: boolean): Fields {
  const security = !c.is_currency
  const fields: Fields = []
  if (security) fields.push(['history.field.name', text(c.name)])
  fields.push(['history.field.symbol', text(c.symbol)])
  if (security)
    fields.push(
      ['history.field.isin', text(c.isin)],
      ['history.field.exchange', exchange(c.namespace, changed)],
    )
  fields.push(['history.field.scale', { kind: 'text', text: String(c.scale) }])
  return fields
}

function metaFields(m: BookMetaDto): Fields {
  return [['history.field.name', text(m.name)]]
}

function settingsFields(s: BookSettingsDto, ctx: DiffContext): Fields {
  return [
    ['history.field.default_currency', commodityRef(s.default_currency, ctx)],
    ['history.field.fiscal_year_start', text(s.fiscal_year_start)],
    [
      'history.field.price_policy',
      { kind: 'key', key: `history.value.price_policy.${s.price_policy}` as MessageKey },
    ],
    [
      'history.field.stale_securities_days',
      { kind: 'text', text: String(s.stale_securities_days) },
    ],
    [
      'history.field.stale_currencies_days',
      { kind: 'text', text: String(s.stale_currencies_days) },
    ],
  ]
}

function fieldsOf(s: EntityStateDto | null, ctx: DiffContext, changed: boolean): Fields | null {
  if (!s) return null
  switch (s.entity) {
    case 'account':
      return accountFields(s.state, ctx)
    case 'price':
      return priceFields(s.state, ctx)
    case 'commodity':
      return commodityFields(s.state, changed)
    case 'book_meta':
      return metaFields(s.state)
    case 'book_settings':
      return settingsFields(s.state, ctx)
    case 'transaction':
      return null
  }
}

/** The changes of one entity, as the history views show them. */
export function diffChange(change: ChangeViewDto, ctx: DiffContext): FieldDiff {
  const kind = !change.before ? 'created' : !change.after ? 'deleted' : 'changed'
  const b = change.before
  const a = change.after
  if ((b ?? a)?.entity === 'transaction') {
    const tb = b?.entity === 'transaction' ? b.state : null
    const ta = a?.entity === 'transaction' ? a.state : null
    return { kind, ...transactionDiff(tb, ta, change, ctx) }
  }
  const changed = kind === 'changed'
  return { kind, fields: compare(fieldsOf(b, ctx, changed), fieldsOf(a, ctx, changed)), lines: [] }
}

function money(value: DecimalText, c: CommodityDto | null, ctx: FormatContext): string {
  return c ? formatMoney(value, commodityView(c), ctx) : value
}

/** A value as text: what screen readers hear, and what the view shows outside amounts. */
export function fieldText(v: FieldValue, t: Translate, ctx: FormatContext): string {
  switch (v.kind) {
    case 'text':
      return v.text
    case 'key':
      return t(v.key, v.params)
    case 'date':
      return formatDate(v.date, ctx, 'medium')
    case 'timestamp':
      return formatTimestamp(v.at, ctx)
    case 'account':
      return v.deleted ? t('history.value.deleted', { name: v.name }) : v.name
    case 'money': {
      const amount = money(v.value, v.commodity, ctx)
      return [v.prefix && t(v.prefix), amount, v.suffix && t(v.suffix)].filter(Boolean).join(' ')
    }
    case 'price':
      return t('history.value.price', {
        symbol: v.commodity,
        price: money(v.value, v.currency, ctx),
      })
    case 'statement':
      return t('history.value.statement', {
        date: formatDate(v.date, ctx, 'medium'),
        balance: money(v.balance, v.commodity, ctx),
      })
  }
}

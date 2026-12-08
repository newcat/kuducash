/**
 * The register's entry form in the UI (FEAT-REGISTER 5–7, M7b plan decision 7). It holds
 * magnitudes as decimal strings and a direction per amount. Turning that into stored
 * splits is the core's job (`save_entry`); the only arithmetic here is the live "left to
 * assign" preview, which the core's answer replaces (CLAUDE.md §5.4).
 */
import Decimal from 'decimal.js'
import type { DecimalText, EntryAmountDto, EntryFormDto, SignModeDto } from '@/api/generated/types'
import type { AmountParse } from '@/i18n/parse/amount'
import type { MessageKey } from '@/i18n/msg'

export type Direction = 'plus' | 'minus'

export interface AmountState {
  magnitude: DecimalText | null
  direction: Direction
}

export interface LineState {
  /** Stable within the form, for Vue keys and error fields. */
  key: string
  split: string | null
  account: string | null
  portion: AmountState
  /** The magnitude in the line account's commodity, when it differs from the currency. */
  converted: DecimalText | null
  /** Typed into by the user: the suggestion no longer follows (Review Focus 5). */
  convertedTouched: boolean
  memo: string
}

/** Fields QuickFill never overwrites once the user typed into them (§6.2). */
export type Touched = 'date' | 'number' | 'category' | 'amount' | 'memo' | 'split'

export interface EntryFormState {
  transaction: string | null
  /** The account the entry is for; empty in a placeholder register until chosen. */
  account: string | null
  date: string
  number: string
  description: string
  total: AmountState
  /** A security register's value in the transaction currency ("Amount in EUR"). */
  totalConverted: DecimalText | null
  totalConvertedTouched: boolean
  memo: string
  lines: LineState[]
  touched: readonly Touched[]
}

let nextKey = 0
export function lineKey(): string {
  nextKey += 1
  return `l${String(nextKey)}`
}

export function emptyLine(direction: Direction): LineState {
  return {
    key: lineKey(),
    split: null,
    account: null,
    portion: { magnitude: null, direction },
    converted: null,
    convertedTouched: false,
    memo: '',
  }
}

export function newForm(opts: {
  account: string | null
  date: string
  defaultDirection: Direction
}): EntryFormState {
  return {
    transaction: null,
    account: opts.account,
    date: opts.date,
    number: '',
    description: '',
    total: { magnitude: null, direction: opts.defaultDirection },
    totalConverted: null,
    totalConvertedTouched: false,
    memo: '',
    lines: [emptyLine(opts.defaultDirection)],
    touched: [],
  }
}

export function touch(s: EntryFormState, field: Touched): EntryFormState {
  return s.touched.includes(field) ? s : { ...s, touched: [...s.touched, field] }
}

const isEmptyLine = (l: LineState) => l.account === null && l.portion.magnitude === null

/** The lines that count: a trailing empty line is the editor's spare (§7.2). */
export function filledLines(s: EntryFormState): LineState[] {
  return s.lines.filter((l, i) => !(i === s.lines.length - 1 && i > 0 && isEmptyLine(l)))
}

/** More than one line: the split editor is open. */
export function isSplit(s: EntryFormState): boolean {
  return filledLines(s).length > 1
}

function signed(magnitude: DecimalText | null, direction: Direction): DecimalText {
  const m = magnitude ?? '0'
  return direction === 'minus' && !new Decimal(m).isZero() ? `-${m}` : m
}

function unsigned(v: DecimalText): { magnitude: DecimalText; direction: Direction | null } {
  const d = new Decimal(v)
  const magnitude = v.startsWith('-') ? v.slice(1) : v
  return { magnitude, direction: d.isZero() ? null : d.isNegative() ? 'minus' : 'plus' }
}

/**
 * The amount typed into an amount field (§5.3): a leading sign sets the direction and a
 * negative result sets "−"; the field keeps the magnitude.
 */
export function directionFromInput(
  text: string,
  parsed: AmountParse | null,
  current: Direction,
): { direction: Direction; magnitude: DecimalText | null } {
  if (parsed === null || !parsed.ok) return { direction: current, magnitude: null }
  const t = text.trim()
  const { magnitude, direction } = unsigned(parsed.value)
  if (t.startsWith('+')) return { direction: 'plus', magnitude }
  if (direction === 'minus') return { direction: 'minus', magnitude }
  return { direction: current, magnitude }
}

export interface DtoOptions {
  sign: SignModeDto
  /** The register's account holds a security: the total's magnitude is shares. */
  security: boolean
  /** Whether a line account's commodity differs from the transaction currency. */
  needsConverted: (account: string) => boolean
}

export function toDto(s: EntryFormState, opts: DtoOptions): EntryFormDto {
  const lines = filledLines(s)
  const totalValue = opts.security
    ? signed(s.totalConverted, s.total.direction)
    : signed(s.total.magnitude, s.total.direction)
  const total: EntryAmountDto = opts.security
    ? { value: totalValue, amount: signed(s.total.magnitude, s.total.direction) }
    : { value: totalValue, amount: null }
  // One line without its own amount is the simple row: it takes the whole total.
  const simple = lines.length === 1 && lines[0]?.portion.magnitude === null
  return {
    transaction: s.transaction,
    account: s.account ?? '',
    sign: opts.sign,
    post_date: s.date,
    number: s.number.trim() === '' ? null : s.number.trim(),
    description: s.description.trim(),
    total,
    memo: s.memo,
    lines: lines.map((l) => {
      const direction = simple ? s.total.direction : l.portion.direction
      const value = simple ? totalValue : signed(l.portion.magnitude, direction)
      const converted = l.account !== null && opts.needsConverted(l.account)
      return {
        split: l.split,
        account: l.account ?? '',
        memo: l.memo,
        portion: { value, amount: converted ? signed(l.converted, direction) : null },
      }
    }),
  }
}

export function fromDto(
  dto: EntryFormDto,
  opts: { security: boolean; defaultDirection: Direction },
): EntryFormState {
  const total = unsigned(opts.security ? (dto.total.amount ?? '0') : dto.total.value)
  const totalDirection =
    total.direction ?? unsigned(dto.total.value).direction ?? opts.defaultDirection
  const simple = dto.lines.length === 1
  return {
    transaction: dto.transaction,
    account: dto.account,
    date: dto.post_date,
    number: dto.number ?? '',
    description: dto.description,
    total: { magnitude: total.magnitude, direction: totalDirection },
    totalConverted: opts.security ? unsigned(dto.total.value).magnitude : null,
    totalConvertedTouched: opts.security,
    memo: dto.memo,
    lines: dto.lines.map((l) => {
      const p = unsigned(l.portion.value)
      return {
        key: lineKey(),
        split: l.split,
        account: l.account,
        // The simple row's line follows the total; a split line has its own amount.
        portion: {
          magnitude: simple ? null : p.magnitude,
          direction: p.direction ?? totalDirection,
        },
        converted: l.portion.amount === null ? null : unsigned(l.portion.amount).magnitude,
        convertedTouched: l.portion.amount !== null,
        memo: l.memo,
      }
    }),
    touched: [],
  }
}

/**
 * QuickFill (§6.2): copies the category or lines, the amount with its direction and the
 * memo from `dto`, except fields the user typed into. Never the date or the number.
 */
export function applyQuickfill(
  s: EntryFormState,
  dto: EntryFormDto,
  opts: { security: boolean; defaultDirection: Direction },
): EntryFormState {
  const from = fromDto(dto, opts)
  const has = (f: Touched) => s.touched.includes(f)
  return {
    ...s,
    total: has('amount') ? s.total : from.total,
    totalConverted: has('amount') ? s.totalConverted : from.totalConverted,
    totalConvertedTouched: has('amount') ? s.totalConvertedTouched : from.totalConvertedTouched,
    memo: has('memo') ? s.memo : from.memo,
    lines: has('category') || has('split') ? s.lines : from.lines,
  }
}

export type Remaining = {
  amount: DecimalText
  kind: 'left' | 'too_much' | 'none'
  direction: Direction
}

const dec = (a: AmountState) => new Decimal(signed(a.magnitude, a.direction))

/**
 * "Left to assign" while typing (§7.2): the total minus the lines, as a preview. `left`
 * keeps the total's direction; `direction` is what a line for the rest would need.
 */
export function leftToAssign(s: EntryFormState): Remaining {
  const rest = filledLines(s).reduce((acc, l) => acc.minus(dec(l.portion)), dec(s.total))
  if (rest.isZero()) return { amount: '0', kind: 'none', direction: s.total.direction }
  const direction: Direction = rest.isNegative() ? 'minus' : 'plus'
  return {
    amount: rest.abs().toString(),
    kind: direction === s.total.direction ? 'left' : 'too_much',
    direction,
  }
}

export interface FieldError {
  key: MessageKey
  params?: Record<string, string>
}

export interface Validation {
  errors: Record<string, FieldError>
  warning: MessageKey | null
}

/**
 * Inline validation before saving (§5.9). Fields: `amount`, `category`, `account`,
 * `totalConverted`, `converted:<line>`, `line:<line>:category`, `line:<line>:amount`.
 */
export function validate(
  s: EntryFormState,
  opts: {
    needsAccount: boolean
    security: boolean
    /** The commodity code a line account needs a converted amount in, or null. */
    convertedCommodity: (account: string) => string | null
    /** The transaction currency's code, for a security register's value. */
    currencyCode?: string
  },
): Validation {
  const errors: Record<string, FieldError> = {}
  if (opts.needsAccount && s.account === null)
    errors.account = { key: 'register.entry.error.account_missing' }
  if (s.total.magnitude === null) errors.amount = { key: 'register.entry.error.amount_missing' }
  if (opts.security && s.totalConverted === null)
    errors.totalConverted = {
      key: 'register.entry.error.converted_missing',
      params: { code: opts.currencyCode ?? '' },
    }
  const lines = filledLines(s)
  const split = lines.length > 1
  for (const l of lines) {
    if (l.account === null)
      errors[split ? `line:${l.key}:category` : 'category'] = {
        key: 'register.entry.error.category_missing',
      }
    if (split && l.portion.magnitude === null)
      errors[`line:${l.key}:amount`] = { key: 'register.entry.error.amount_missing' }
    const code = l.account === null ? null : opts.convertedCommodity(l.account)
    if (code !== null && l.converted === null)
      errors[`converted:${l.key}`] = {
        key: 'register.entry.error.converted_missing',
        params: { code },
      }
  }
  const zero = s.total.magnitude !== null && new Decimal(s.total.magnitude).isZero()
  return { errors, warning: zero ? 'register.entry.warning.zero_amount' : null }
}

const sameAmount = (a: AmountState, b: AmountState) =>
  a.magnitude === b.magnitude && a.direction === b.direction

/**
 * Whether an edit changes what a reconciliation relied on (§10.5): the date, the amounts,
 * or the accounts and lines. The description, number and memos don't count.
 */
export function touchesReconciled(initial: EntryFormState, current: EntryFormState): boolean {
  if (initial.date !== current.date || initial.account !== current.account) return true
  if (
    !sameAmount(initial.total, current.total) ||
    initial.totalConverted !== current.totalConverted
  )
    return true
  const a = filledLines(initial)
  const b = filledLines(current)
  if (a.length !== b.length) return true
  return a.some((l, i) => {
    const m = b[i]
    return (
      m === undefined ||
      l.account !== m.account ||
      !sameAmount(l.portion, m.portion) ||
      l.converted !== m.converted
    )
  })
}

export function isDirty(initial: EntryFormState, current: EntryFormState): boolean {
  const strip = (s: EntryFormState) => ({
    ...s,
    touched: [],
    lines: filledLines(s).map((l) => ({ ...l, key: '' })),
  })
  return JSON.stringify(strip(initial)) !== JSON.stringify(strip(current))
}

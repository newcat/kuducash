/**
 * The register's entry form in the UI (FEAT-REGISTER 5–7, M7b plan decision 7). It holds
 * magnitudes as decimal strings and a direction per amount. Turning that into stored
 * splits is the core's job (`save_entry`); the only arithmetic here is the live "left to
 * assign" preview, which the core's answer replaces (CLAUDE.md §5.4).
 */
import Decimal from 'decimal.js'
import type {
  DecimalText,
  EntryAmountDto,
  EntryFormDto,
  ReconcileDto,
  SignModeDto,
  SplitDto,
  TransactionDraftDto,
  TransactionDto,
} from '@/api/generated/types'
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
export type Touched = 'date' | 'number' | 'category' | 'amount' | 'notes' | 'split'

export interface EntryFormState {
  transaction: string | null
  /**
   * The transaction currency the values are in: the stored one for an edit or a copy;
   * null for a new entry, which takes the register's (FEAT-REGISTER 5.6).
   */
  currency: string | null
  /** The account the entry is for; empty in a placeholder register until chosen. */
  account: string | null
  date: string
  number: string
  description: string
  total: AmountState
  /**
   * The total's value in the transaction currency ("Amount in EUR"), when the account's
   * commodity differs from it (a security, or a transfer in another currency).
   */
  totalConverted: DecimalText | null
  totalConvertedTouched: boolean
  /** The memo of this account's split, edited in the split editor (FEAT-REGISTER 7.2). */
  memo: string
  /** The transaction's notes: the register's "Note" (FEAT-REGISTER 5.2.7). */
  notes: string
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
    currency: null,
    account: opts.account,
    date: opts.date,
    number: '',
    description: '',
    total: { magnitude: null, direction: opts.defaultDirection },
    totalConverted: null,
    totalConvertedTouched: false,
    memo: '',
    notes: '',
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
  /**
   * The account's commodity differs from the transaction currency: the total's magnitude
   * is in that commodity (shares, or USD in a EUR transaction), its value `totalConverted`.
   */
  ownConverted: boolean
  /** Whether a line account's commodity differs from the transaction currency. */
  needsConverted: (account: string) => boolean
}

export function toDto(s: EntryFormState, opts: DtoOptions): EntryFormDto {
  const lines = filledLines(s)
  const totalValue = opts.ownConverted
    ? signed(s.totalConverted, s.total.direction)
    : signed(s.total.magnitude, s.total.direction)
  const total: EntryAmountDto = opts.ownConverted
    ? { value: totalValue, amount: signed(s.total.magnitude, s.total.direction) }
    : { value: totalValue, amount: null }
  // One line without its own amount is the simple row: it takes the whole total.
  const simple = lines.length === 1 && lines[0]?.portion.magnitude === null
  return {
    transaction: s.transaction,
    account: s.account ?? '',
    currency: s.currency,
    sign: opts.sign,
    post_date: s.date,
    number: s.number.trim() === '' ? null : s.number.trim(),
    description: s.description.trim(),
    total,
    memo: s.memo,
    notes: s.notes,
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

export function fromDto(dto: EntryFormDto, opts: { defaultDirection: Direction }): EntryFormState {
  // An amount of its own: the account's commodity differs from the transaction currency.
  const own = dto.total.amount !== null
  const total = unsigned(dto.total.amount ?? dto.total.value)
  const totalDirection =
    total.direction ?? unsigned(dto.total.value).direction ?? opts.defaultDirection
  const simple = dto.lines.length === 1
  return {
    transaction: dto.transaction,
    currency: dto.currency,
    account: dto.account,
    date: dto.post_date,
    number: dto.number ?? '',
    description: dto.description,
    total: { magnitude: total.magnitude, direction: totalDirection },
    totalConverted: own ? unsigned(dto.total.value).magnitude : null,
    totalConvertedTouched: own,
    memo: dto.memo,
    notes: dto.notes,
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
 * QuickFill (§6.2): copies the category or lines with their memos, this account's memo,
 * the amount with its direction and the note from `dto`, except fields the user typed
 * into. Never the date or the number.
 */
export function applyQuickfill(
  s: EntryFormState,
  dto: EntryFormDto,
  opts: { defaultDirection: Direction },
): EntryFormState {
  const from = fromDto(dto, opts)
  const has = (f: Touched) => s.touched.includes(f)
  return {
    ...s,
    // The copied values are in the copied transaction's currency.
    currency: has('amount') ? s.currency : from.currency,
    total: has('amount') ? s.total : from.total,
    totalConverted: has('amount') ? s.totalConverted : from.totalConverted,
    totalConvertedTouched: has('amount') ? s.totalConvertedTouched : from.totalConvertedTouched,
    notes: has('notes') ? s.notes : from.notes,
    // This account's memo is edited with the lines, in the split editor.
    memo: has('split') ? s.memo : from.memo,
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
    ownConverted: boolean
    /** The commodity code a line account needs a converted amount in, or null. */
    convertedCommodity: (account: string) => string | null
    /** The transaction currency's code, for the total's value in it. */
    currencyCode?: string
  },
): Validation {
  const errors: Record<string, FieldError> = {}
  if (opts.needsAccount && s.account === null)
    errors.account = { key: 'register.entry.error.account_missing' }
  if (s.total.magnitude === null) errors.amount = { key: 'register.entry.error.amount_missing' }
  if (opts.ownConverted && s.totalConverted === null)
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

// --- The plain split editor (FEAT-REGISTER 7.2, 7.4, 7.5) ---

/**
 * Keeps exactly one empty line at the end, where the next line is typed. An empty line
 * already there stays (with its key, so focus in it survives).
 */
export function withSpare(s: EntryFormState): EntryFormState {
  let end = s.lines.length
  while (end > 0 && isEmptyLine(s.lines[end - 1] as LineState)) end--
  const spare = s.lines[end] ?? emptyLine(s.total.direction)
  return { ...s, lines: [...s.lines.slice(0, end), spare] }
}

/** Opens the editor from the simple row: its line takes the whole total (§7.2). */
export function openSplit(s: EntryFormState): EntryFormState {
  const lines = filledLines(s).map((l) =>
    l.portion.magnitude === null ? { ...l, portion: { ...s.total } } : l,
  )
  return withSpare({ ...s, lines })
}

/**
 * Removes a line. Down to one line, the editor collapses back to the simple row, whose
 * line follows the total again (§7.5).
 */
export function removeLine(s: EntryFormState, key: string): EntryFormState {
  const left = filledLines(s).filter((l) => l.key !== key)
  if (left.length <= 1) {
    const only = left[0]
    return {
      ...s,
      lines: [
        only === undefined
          ? emptyLine(s.total.direction)
          : { ...only, portion: { magnitude: null, direction: s.total.direction } },
      ],
    }
  }
  return withSpare({ ...s, lines: left })
}

/** "Put the rest in…": the empty line takes what is left to assign (§7.4). */
export function putRest(s: EntryFormState): { form: EntryFormState; key: string } {
  const rest = leftToAssign(s)
  const spare = withSpare(s)
  const last = spare.lines[spare.lines.length - 1] as LineState
  const filled: LineState = {
    ...last,
    portion: { magnitude: rest.amount, direction: rest.direction },
  }
  return {
    form: withSpare({ ...spare, lines: [...spare.lines.slice(0, -1), filled] }),
    key: filled.key,
  }
}

// --- The expert split editor (FEAT-REGISTER 7.3; M7b plan decision 10) ---

export type Side = 'debit' | 'credit'

/** One split as the expert editor shows it: unsigned, on its debit or credit side. */
export interface ExpertLine {
  key: string
  split: string | null
  account: string | null
  memo: string
  action: string
  reconcile: ReconcileDto
  side: Side
  /** In the transaction currency. */
  value: DecimalText | null
  /** In the account's commodity, when it differs from the transaction currency. */
  amount: DecimalText | null
}

export interface ExpertState {
  currency: string
  lines: ExpertLine[]
}

const NOT_RECONCILED: ReconcileDto = { kind: 'not_reconciled' }

export function emptyExpertLine(side: Side = 'debit'): ExpertLine {
  return {
    key: lineKey(),
    split: null,
    account: null,
    memo: '',
    action: '',
    reconcile: NOT_RECONCILED,
    side,
    value: null,
    amount: null,
  }
}

const sideOf = (d: Direction, flip: boolean): Side => ((d === 'plus') !== flip ? 'debit' : 'credit')

/** What an expert line keeps of the stored split it edits: its id, action and state. */
function keptOf(split: SplitDto | undefined): Pick<ExpertLine, 'split' | 'action' | 'reconcile'> {
  return split === undefined
    ? { split: null, action: '', reconcile: NOT_RECONCILED }
    : { split: split.id, action: split.action ?? '', reconcile: split.reconcile }
}

/**
 * The form as expert lines: this account's split first, then the others on the opposite
 * side. The form is in expert signs, where `plus` is a debit. For an edit, `stored` is the
 * transaction as stored: every line keeps its split's id, action and reconcile state, as
 * `save_entry` would (final review).
 */
export function toExpert(
  s: EntryFormState,
  currency: string,
  ownConverted = false,
  stored: TransactionDto | null = null,
): ExpertState {
  const splits = stored?.splits ?? []
  const byId = (id: string | null) => splits.find((x) => x.id === id)
  // This account's split, unless a line edits it (as the core picks it, form_to_draft).
  const ownSplit = splits.find(
    (x) => x.account === s.account && s.lines.every((l) => l.split !== x.id),
  )
  const own: ExpertLine = {
    ...emptyExpertLine(sideOf(s.total.direction, false)),
    ...keptOf(ownSplit),
    account: s.account,
    memo: s.memo,
    value: ownConverted ? s.totalConverted : s.total.magnitude,
    amount: ownConverted ? s.total.magnitude : null,
  }
  const lines = filledLines(s).map((l): ExpertLine => {
    const portion = l.portion.magnitude === null ? s.total : l.portion
    return {
      ...emptyExpertLine(sideOf(portion.direction, true)),
      ...keptOf(byId(l.split)),
      split: l.split,
      account: l.account,
      memo: l.memo,
      value: portion.magnitude,
      amount: l.converted,
    }
  })
  return { currency, lines: [own, ...lines] }
}

const signedSide = (m: DecimalText, side: Side) =>
  side === 'credit' && !new Decimal(m).isZero() ? `-${m}` : m
const isEmptyExpert = (l: ExpertLine) => l.account === null && l.value === null

/** Σ values, a preview of the imbalance the core decides on (§7.3). */
export function imbalance(e: ExpertState): DecimalText {
  return e.lines
    .filter((l) => l.value !== null)
    .reduce((acc, l) => acc.plus(signedSide(l.value as DecimalText, l.side)), new Decimal(0))
    .toString()
}

export function expertDraft(
  e: ExpertState,
  header: Pick<EntryFormState, 'date' | 'number' | 'description' | 'notes'>,
  needsAmount: (account: string) => boolean,
): TransactionDraftDto {
  return {
    currency: e.currency,
    post_date: header.date,
    number: header.number.trim() === '' ? null : header.number.trim(),
    description: header.description.trim(),
    notes: header.notes.trim() === '' ? null : header.notes,
    splits: e.lines
      .filter((l) => !isEmptyExpert(l))
      .map((l) => {
        const value = signedSide(l.value ?? '0', l.side)
        const own = l.account !== null && needsAmount(l.account) && l.amount !== null
        return {
          id: l.split,
          account: l.account ?? '',
          value,
          amount: own ? signedSide(l.amount as DecimalText, l.side) : value,
          memo: l.memo,
          action: l.action.trim() === '' ? null : l.action.trim(),
          reconcile: l.reconcile,
        }
      }),
  }
}

/** A new entry left unfinished, kept as the register's draft (UX-APP-SHELL 4.6). */
export interface EntrySnapshot {
  form: EntryFormState
  expert: ExpertState | null
}

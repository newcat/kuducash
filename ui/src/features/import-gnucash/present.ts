import type {
  AdjustmentDto,
  ImportAmountDto,
  ItemRefDto,
  KindCountDto,
  ProblemDto,
} from '@/api/generated/types'
import type { FormatContext, Translate } from '@/i18n/context'
import { exact, numberFormat } from '@/i18n/format/cache'
import { formatDate } from '@/i18n/format/date'
import { formatDecimal, joinParts } from '@/i18n/format/number'

/**
 * The texts of the check and the report (FEAT-IMPORT-GNUCASH 9, 10, UX notes): items,
 * problems, adjustments and not-imported kinds, from the catalog. Plain mode speaks of
 * accounts and categories; expert mode adds GnuCash types and class names.
 */
export interface PresentContext {
  t: Translate
  format: FormatContext
  expert: boolean
}

/** The problem kinds in the order the core lists them (section 9.4). */
export const PROBLEM_KINDS = [
  'unsupported_currencies',
  'unbalanced',
  'inexact',
  'too_many_digits',
  'opposite_signs',
  'amount_differs_from_value',
  'post_date_out_of_range',
  'currency_not_a_currency',
  'income_expense_in_security',
  'missing_reference',
] as const

/** Adjustments shown as one line with their count; the saved report lists the items
 * (section 9.2). */
export const COUNTED_ADJUSTMENTS: ReadonlySet<string> = new Set([
  'prices_merged',
  'price_rounded',
  'price_skipped',
  'entered_at_missing',
  'reconcile_date_missing',
])

const SHORTENED: Readonly<Record<string, string>> = {
  account_name_shortened: 'name',
  account_code_shortened: 'code',
  account_description_shortened: 'description',
  number_shortened: 'number',
  description_shortened: 'description',
  memo_shortened: 'memo',
  action_shortened: 'action',
}

/** An amount of the import: a currency by its ISO code, a security by its symbol. */
export function formatImportAmount(a: ImportAmountDto, format: FormatContext): string {
  const dot = a.amount.indexOf('.')
  const scale = dot < 0 ? 0 : a.amount.length - dot - 1
  if (/^[A-Z]{3}$/.test(a.commodity)) {
    const f = numberFormat(format.formats, {
      style: 'currency',
      currency: a.commodity,
      currencyDisplay: a.commodity === format.defaultCurrency ? 'narrowSymbol' : 'code',
      minimumFractionDigits: scale,
      maximumFractionDigits: scale,
    })
    return joinParts(f.formatToParts(exact(a.amount)))
  }
  return `${formatDecimal(a.amount, format.formats, scale)} ${a.commodity}`
}

/** A count in the locale's format. */
export function formatCount(n: number, format: FormatContext): string {
  return numberFormat(format.formats, { maximumFractionDigits: 0 }).format(n)
}

const fullName = (path: readonly string[]) => path.join(' › ')

/** The item an adjustment or problem is about (section 9.2). */
export function itemName(item: ItemRefDto, c: PresentContext): string {
  switch (item.type) {
    case 'account':
      return fullName(item.path)
    case 'transaction': {
      const date =
        item.date === null ? c.t('import.item.no_date') : formatDate(item.date, c.format, 'medium')
      const description =
        item.description === '' ? c.t('import.item.no_description') : item.description
      return `${date} · ${description}`
    }
    case 'security':
      return c.expert ? `${item.namespace}:${item.symbol}` : item.symbol
    case 'price':
      return c.t('import.item.price', {
        security: item.commodity,
        currency: item.currency,
        date: formatDate(item.date, c.format, 'medium'),
      })
    case 'commodity':
      return item.code
    case 'book':
      return c.t('import.item.book')
  }
}

/** A problem kind's group heading. */
export function problemKindLabel(kind: string, c: PresentContext): string {
  return c.t(`import.problem_kind.${kind}`)
}

/** What is wrong (section 9.3), e.g. "Doesn't balance: off by EUR 0.50". */
export function problemText(p: ProblemDto, c: PresentContext): string {
  switch (p.kind) {
    case 'unsupported_currencies':
      return c.t('import.problem.unsupported_currencies', { codes: p.codes.join(', ') })
    case 'unbalanced':
      return c.t('import.problem.unbalanced', {
        off: p.off === null ? '' : formatImportAmount(p.off, c.format),
      })
    case 'opposite_signs':
    case 'amount_differs_from_value':
    case 'income_expense_in_security':
      return c.t(`import.problem.${p.kind}.${c.expert ? 'expert' : 'plain'}`)
    default:
      return c.t(`import.problem.${p.kind}`)
  }
}

/** One problem as a line: the item, its account and amount, then what is wrong. */
export function problemLine(p: ProblemDto, c: PresentContext): string {
  // A book-wide problem (unsupported currencies) is its own sentence.
  if (p.item.type === 'book') return problemText(p, c)
  const parts = [itemName(p.item, c)]
  if (p.account !== null) parts.push(fullName(p.account))
  if (p.amount !== null) parts.push(formatImportAmount(p.amount, c.format))
  return `${parts.join(' · ')}: ${problemText(p, c)}`
}

/** An adjustment kind's group heading. */
export function adjustmentKindLabel(kind: string, c: PresentContext): string {
  return c.t(`import.adjustment_kind.${kind}`)
}

const classLabel = (code: string | null, c: PresentContext) =>
  code === null ? '' : c.t(`accounts.class.${code}.expert`)

/** What changed and why (section 9.2). */
export function adjustmentText(a: AdjustmentDto, c: PresentContext): string {
  const params = { from: a.from ?? '', to: a.to ?? '' }
  const field = SHORTENED[a.kind]
  if (field !== undefined) {
    return c.t('import.adjustment.shortened', { field: c.t(`import.field.${field}`) })
  }
  switch (a.kind) {
    case 'moved_to_top':
      return c.expert
        ? c.t('import.adjustment.moved_to_top.expert', {
            from: classLabel(a.from, c),
            to: classLabel(a.to, c),
          })
        : c.t('import.adjustment.moved_to_top.plain')
    case 'namespace_changed':
    case 'kind_to_other':
    case 'placeholder_with_splits':
    case 'trading_account':
      return c.t(`import.adjustment.${a.kind}.${c.expert ? 'expert' : 'plain'}`, params)
    default:
      return c.t(`import.adjustment.${a.kind}`, params)
  }
}

/** One adjustment as a line: the item, then what changed. */
export function adjustmentLine(a: AdjustmentDto, c: PresentContext): string {
  if (a.item.type === 'book') return adjustmentText(a, c)
  return `${itemName(a.item, c)}: ${adjustmentText(a, c)}`
}

/** A not-imported kind with its count (section 10). */
export function notImportedLine(k: KindCountDto, c: PresentContext): string {
  return c.t('import.not_imported_line', {
    kind: c.t(`import.not_imported.${k.kind}`),
    count: formatCount(k.count, c.format),
  })
}

/** Items grouped by kind in the order of `order` (kinds missing there go last), with the
 * count per kind. */
export function groupByKind<T extends { kind: string }>(
  items: readonly T[],
  order: readonly string[] = [],
): { kind: string; items: T[] }[] {
  const groups = new Map<string, T[]>()
  for (const item of items) {
    const g = groups.get(item.kind)
    if (g) g.push(item)
    else groups.set(item.kind, [item])
  }
  const rank = (k: string) => {
    const i = order.indexOf(k)
    return i < 0 ? order.length : i
  }
  return [...groups.entries()]
    .sort(([a], [b]) => rank(a) - rank(b))
    .map(([kind, list]) => ({ kind, items: list }))
}

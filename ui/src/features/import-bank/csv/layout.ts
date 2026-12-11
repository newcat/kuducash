import type {
  CsvDateFormatDto,
  CsvHintsDto,
  CsvLayoutDto,
  CsvRoleDto,
  DateText,
} from '@/api/generated/types'
import type { FormatContext } from '@/i18n/context'
import { separatorsFor } from '@/i18n/parse/separators'

/** The roles in the order the pickers list them (FEAT-IMPORT-CSV 3.2). */
export const ROLES: readonly CsvRoleDto[] = [
  'ignore',
  'date',
  'amount',
  'money_in',
  'money_out',
  'direction',
  'description',
  'payment_text',
  'number',
  'bank_ref',
  'balance',
  'currency',
]

/** The date formats in the order of FEAT-IMPORT-CSV 3.4. */
export const DATE_FORMATS: readonly CsvDateFormatDto[] = [
  'ymd',
  'dmy_dot',
  'dmy_slash',
  'mdy_slash',
  'dmy_dash',
  'ymd_compact',
  'dmy_dot_short',
  'dmy_slash_short',
  'mdy_slash_short',
]

/** Roles that may sit on several columns; every other role is on one column at most. */
const REPEATABLE: readonly CsvRoleDto[] = ['ignore', 'description', 'payment_text']

/** Roles that exclude each other because they are different ways to give the amount. */
const REPLACES: Partial<Record<CsvRoleDto, readonly CsvRoleDto[]>> = {
  amount: ['money_in', 'money_out'],
  money_in: ['amount', 'direction'],
  money_out: ['amount', 'direction'],
  direction: ['money_in', 'money_out'],
}

/**
 * `layout` with `role` on `column` (FEAT-IMPORT-CSV 3.2, 3.3). An exclusive role leaves
 * any other column that had it; the amount forms replace each other. The UI doesn't
 * decide whether the result is complete: the core says what is missing.
 */
export function withRole(layout: CsvLayoutDto, column: number, role: CsvRoleDto): CsvLayoutDto {
  const gone = REPLACES[role] ?? []
  const roles = layout.roles.map((r, i): CsvRoleDto => {
    if (i === column) return role
    if (r === role && !REPEATABLE.includes(role)) return 'ignore'
    if (gone.includes(r)) return 'ignore'
    return r
  })
  return { ...layout, roles }
}

/** Order and separator of the parts of a numeric date, to find a CSV format. */
function dateFormatOf(locale: string): CsvDateFormatDto | null {
  const parts = new Intl.DateTimeFormat(locale, {
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
    timeZone: 'UTC',
  }).formatToParts(Date.UTC(2026, 10, 3))
  const order = parts
    .filter((p) => p.type === 'day' || p.type === 'month' || p.type === 'year')
    .map((p) => p.type[0])
    .join('')
  const separator = parts.find((p) => p.type === 'literal')?.value.trim() ?? ''
  const key = `${order}${separator}`
  const known: Record<string, CsvDateFormatDto> = {
    'ymd-': 'ymd',
    'dmy.': 'dmy_dot',
    'dmy/': 'dmy_slash',
    'mdy/': 'mdy_slash',
    'dmy-': 'dmy_dash',
  }
  return known[key] ?? null
}

/**
 * What the file doesn't say but the user's settings do (FEAT-IMPORT-CSV 4.4, 4.5): the
 * decimal separator and the date format of the number and date formats in use. The
 * core only uses them to break ties between guesses.
 */
export function csvHints(ctx: FormatContext, today: DateText): CsvHintsDto {
  return {
    today,
    date_format: ctx.dateFormat === 'iso' ? 'ymd' : dateFormatOf(ctx.formats),
    decimal: separatorsFor(ctx.formats).decimal === ',' ? 'comma' : 'point',
  }
}

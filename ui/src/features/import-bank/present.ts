import { OcashError } from '@/api/errors'
import { presentError } from '@/api/present'
import type { Translate } from '@/i18n/context'

/**
 * The message of a failed read, upload or import (FEAT-IMPORT-BANK UX notes, Errors). The
 * codes the GnuCash import shares (`import.unreadable`, `import.too_large`) are worded for
 * statements here; every message says what to do next (P8).
 */
export function statementError(e: unknown, t: Translate, te: (key: string) => boolean): string {
  const err = OcashError.from(e)
  switch (err.code) {
    case 'import.unreadable':
      return t('import_bank.error.unreadable')
    case 'import.too_large':
      return t('import_bank.error.too_large')
    default:
      return presentError(err, t, te).message
  }
}

/** How a review row's status reads (FEAT-IMPORT-BANK 5.2): an icon and text, never colour alone. */
export const STATUS_KEY = {
  new: 'import_bank.status.new',
  match: 'import_bank.status.match',
  already_imported: 'import_bank.status.already_imported',
  skipped: 'import_bank.status.skipped',
  problem: 'import_bank.status.problem',
} as const

/** The filters, in the order of FEAT-IMPORT-BANK 5.5. */
export const FILTERS = [
  'all',
  'needs_category',
  'matches',
  'already_imported',
  'skipped',
  'problems',
] as const

/**
 * Why a line is skipped or a problem, in words: a duplicate names the line it repeats; a
 * problem code has its own text (sections 4.8 and 6.1). Null for a line without a reason.
 */
export function reasonText(
  reason: string | null,
  t: Translate,
  formatDate: (date: string) => string,
): string | null {
  if (reason === null) return null
  if (reason.startsWith('duplicate:')) {
    return t('import_bank.reason.duplicate', {
      date: formatDate(reason.slice('duplicate:'.length)),
    })
  }
  return t(`error.${reason}`)
}

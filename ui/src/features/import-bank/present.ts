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

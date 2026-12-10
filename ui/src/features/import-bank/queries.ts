import type { OcashClient } from '@/api/client'
import type { StatementTextsDto } from '@/api/generated/types'
import type { Translate } from '@/i18n/context'
import { runImportJob, type ImportJob } from '@/features/import-gnucash/queries'

/** The texts the core writes into imported transactions, in the UI language
 * (FEAT-IMPORT-BANK 4). `{n}`, `{field}` and `{text}` are filled in by the core. */
export function statementTexts(t: Translate): StatementTextsDto {
  const keep = { n: '{n}', field: '{field}', text: '{text}' }
  return {
    payments: t('import_bank.texts.payments', keep),
    in_statement: t('import_bank.texts.in_statement', keep),
    labels: [
      t('import_bank.texts.label_description'),
      t('import_bank.texts.label_number'),
      t('import_bank.texts.label_memo'),
    ],
  }
}

/** Runs a statement operation on `source`, polling `statement_progress` until it ends. */
export function runStatementJob<T>(
  client: OcashClient,
  source: string,
  start: () => Promise<T>,
): ImportJob<T> {
  return runImportJob(client, source, start, {
    progress: 'statement_progress',
    cancel: 'cancel_statement',
  })
}

/** How long a read takes before progress and Cancel are shown (UX-PRINCIPLES P6). */
export const PROGRESS_AFTER_MS = 300

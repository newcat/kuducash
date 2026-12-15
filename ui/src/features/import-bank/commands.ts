import type { Router } from 'vue-router'
import type { KuduCashClient } from '@/api/client'
import { KuduCashError } from '@/api/errors'

/**
 * The entry points of FEAT-IMPORT-BANK 1 that aren't commands of an account: starting the
 * flow, and a file dropped on a window with an open book.
 */

export interface StartDeps {
  router: Router
  /** The target account; null asks for it first (section 1.2). */
  accountId: string | null
  /** An import source already made for the file (a dropped file), kept for the view. */
  source?: string
  /** Opens the target account dialog; it continues with `source`. */
  ask: (source: string | null) => void
}

/** Opens the import view for `accountId`, or asks which account first. */
export async function startStatementImport(d: StartDeps): Promise<void> {
  if (d.accountId === null) {
    d.ask(d.source ?? null)
    return
  }
  const path = `/accounts/${d.accountId}/import`
  await d.router.push(d.source ? { path, query: { source: d.source } } : { path })
}

export interface DropDeps {
  client: KuduCashClient
  router: Router
  /** The open register's account when it is eligible, else null (section 1.4). */
  registerAccount: () => string | null
  ask: (source: string | null) => void
  report: (error: unknown) => void
}

/**
 * A file dropped on a window with an open book (section 1.4): a statement starts the flow.
 * Returns false when the file isn't a statement, so the caller can try the GnuCash import
 * (whose refusal keeps the FEAT-BOOK-CREATE 4.4 message).
 */
export async function dropStatement(path: string, d: DropDeps): Promise<boolean> {
  try {
    const source = await d.client.createImportSource({ path }, 'statement')
    await startStatementImport({
      router: d.router,
      accountId: d.registerAccount(),
      source: source.source,
      ask: d.ask,
    })
    return true
  } catch (e) {
    if (e instanceof KuduCashError && e.code === 'import.not_a_statement') return false
    d.report(e)
    return true
  }
}

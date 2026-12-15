import type { Router } from 'vue-router'
import type { KuduCashClient } from '@/api/client'
import { KuduCashError } from '@/api/errors'
import type { ImportSourceDto } from '@/api/generated/types'
import { defineCommand, type Command } from '@/commands/registry'
import type { Platform } from '@/platform/platform'
import type { useShellStore } from '@/stores/shell'

/**
 * The entry points of FEAT-IMPORT-GNUCASH 1: the command `book.importGnucash` and files
 * dropped on a window.
 */

export interface ImportCommandDeps {
  router: Router
  shell: ReturnType<typeof useShellStore>
  platform: Platform
  report: (error: unknown) => void
}

/** `book.importGnucash` (section 15): on the start screen, and always on desktop, where an
 * open book's window opens the flow in a new window (section 1.1). */
export function importGnucashCommand(d: ImportCommandDeps): Command {
  const desktop = d.platform.mode === 'desktop'
  return defineCommand({
    id: 'book.importGnucash',
    label: 'command.book.import_gnucash',
    context: 'global',
    group: 'book',
    available: () => desktop || d.shell.state.kind === 'start',
    run: async () => {
      try {
        if (d.shell.state.kind === 'open') await d.platform.openImportWindow(null)
        else await d.router.push('/start/import')
      } catch (e) {
        d.report(e)
      }
    },
  })
}

/** The import source for a dropped or chosen path; null when the file isn't a GnuCash
 * book (the FEAT-BOOK-CREATE 4.4 message applies). Other errors are thrown. */
export async function sourceForPath(
  client: KuduCashClient,
  path: string,
): Promise<ImportSourceDto | null> {
  try {
    return await client.createImportSource({ path })
  } catch (e) {
    if (e instanceof KuduCashError && e.code === 'import.not_a_gnucash_book') return null
    throw e
  }
}

/** Whether a dropped file is a KuduCash book, which opens as before. */
export const isKuduCashFile = (path: string) => /\.kuducash$/i.test(path)

/**
 * A file other than a KuduCash book dropped on a window with an open book (section 1.2): a
 * GnuCash book opens the flow in a new window, which reads it again, so the source made
 * here is discarded. Returns false for a file that isn't a GnuCash book, after calling
 * `notBook` if given (FEAT-BOOK-CREATE 4.4); the caller may then try another reader, such
 * as the statement import, which accepts any text file as CSV (FEAT-IMPORT-CSV 1).
 */
export async function dropOnOpenWindow(
  path: string,
  d: {
    client: KuduCashClient
    platform: Platform
    notBook?: () => void
    report: (error: unknown) => void
  },
): Promise<boolean> {
  try {
    const source = await sourceForPath(d.client, path)
    if (source === null) {
      d.notBook?.()
      return false
    }
    await d.client.call('discard_import_source', { source: source.source })
    await d.platform.openImportWindow(path)
  } catch (e) {
    d.report(e)
  }
  return true
}

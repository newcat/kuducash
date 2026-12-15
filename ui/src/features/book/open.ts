import type { Router } from 'vue-router'
import type { KuduCashClient } from '@/api/client'
import type { OpenResultDto } from '@/api/generated/types'
import { routeAfterOpen } from '@/stores/book-storage'
import type { useRecentBooks } from '@/stores/recent'
import type { useShellStore } from '@/stores/shell'

/** An outcome of opening that the originating screen shows inline (UX-APP-SHELL 1.1, AC2). */
export type OpenProblem = Exclude<
  OpenResultDto,
  { kind: 'opened' } | { kind: 'needs_key' } | { kind: 'needs_migration' }
>

export interface OpenDeps {
  client: KuduCashClient
  router: Router
  shell: ReturnType<typeof useShellStore>
  recent: ReturnType<typeof useRecentBooks>
}

/**
 * Opens the desktop book at `path` (FEAT-BOOK-CREATE 4): in the window that already shows
 * it, in a new window if this one has a book, or here. Returns a problem to show inline, or
 * null when the shell moved on (or another window took over).
 */
export async function openBookAt(path: string, d: OpenDeps): Promise<OpenProblem | null> {
  const placed = await d.client.call('request_open', { path })
  if (placed.kind !== 'here') return null
  const { result, remembered_key_failed } = await d.client.call('open_book', {
    path,
    key: null,
    remember: false,
  })
  const target = { mode: 'desktop', path, name: d.recent.nameOf(path) } as const
  switch (result.kind) {
    case 'opened':
      d.recent.touch(path, result.book.name)
      d.shell.opened(result.book, { ...target, name: result.book.name })
      await d.router.push(routeAfterOpen(result.book.book_id))
      return null
    case 'needs_key':
      d.shell.unlockFor(target, { reason: remembered_key_failed ? 'remembered_failed' : null })
      return null
    case 'needs_migration':
      d.shell.migrationFor(target, result.backup_file_name, result.format_version)
      return null
    default:
      return result
  }
}

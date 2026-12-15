import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it } from 'vitest'
import { createMemoryHistory } from 'vue-router'
import { createMockClient, type MockHandlers } from '@/api/mock'
import type { OpenResultDto } from '@/api/generated/types'
import { createKuduCashRouter } from '@/shell/router'
import { writeBookState } from '@/stores/book-storage'
import { useRecentBooks } from '@/stores/recent'
import { useShellStore } from '@/stores/shell'
import { BOOK } from '@/test/shell'
import { openBookAt } from './open'

const PATH = '/books/Household.kuducash'

function setup(handlers: MockHandlers) {
  const client = createMockClient(handlers, 'desktop')
  const router = createKuduCashRouter(createMemoryHistory())
  const shell = useShellStore()
  shell.attach(client, router)
  const recent = useRecentBooks()
  return { client, router, shell, recent, deps: { client, router, shell, recent } }
}

const opens = (result: OpenResultDto, remembered_key_failed = false): MockHandlers => ({
  request_open: () => ({ kind: 'here' }),
  open_book: () => ({ result, remembered_key_failed }),
})

describe('openBookAt', () => {
  beforeEach(() => {
    localStorage.clear()
    setActivePinia(createPinia())
  })

  it('UX-APP-SHELL-AC23: request_open new_window leaves this window on start', async () => {
    const { client, shell, deps } = setup({
      request_open: () => ({ kind: 'new_window', label: 'book-1' }),
    })
    expect(await openBookAt(PATH, deps)).toBeNull()
    expect(client.calls.map((c) => c.name)).toEqual(['request_open'])
    expect(shell.state.kind).toBe('start')
  })

  it('UX-APP-SHELL-AC23: a book open in another window is focused there, nothing opens here', async () => {
    const { client, shell, deps } = setup({
      request_open: () => ({ kind: 'focused', label: 'main' }),
    })
    expect(await openBookAt(PATH, deps)).toBeNull()
    expect(client.calls.map((c) => c.name)).toEqual(['request_open'])
    expect(shell.state.kind).toBe('start')
  })

  it('UX-APP-SHELL 4.4: opening goes to the stored last route of that book', async () => {
    writeBookState(BOOK.book_id, { lastRoute: '/accounts/checking' })
    const { client, router, shell, recent, deps } = setup(opens({ kind: 'opened', book: BOOK }))
    expect(await openBookAt(PATH, deps)).toBeNull()
    expect(client.calls[1]).toEqual({
      name: 'open_book',
      request: { path: PATH, key: null, remember: false },
    })
    expect(shell.state).toMatchObject({ kind: 'open', book: BOOK })
    expect(shell.target).toEqual({ mode: 'desktop', path: PATH, name: 'Household' })
    expect(recent.books[0]).toEqual({ path: PATH, name: 'Household' })
    expect(router.currentRoute.value.fullPath).toBe('/accounts/checking')
  })

  it('without a stored route, opening goes to Overview; an unsafe stored route is ignored', async () => {
    writeBookState(BOOK.book_id, { lastRoute: '//evil.example' })
    const { router, deps } = setup(opens({ kind: 'opened', book: BOOK }))
    await openBookAt(PATH, deps)
    expect(router.currentRoute.value.fullPath).toBe('/overview')
  })

  it('needs_key leads to unlock for that book, named from the recent list', async () => {
    const { shell, recent, deps } = setup(opens({ kind: 'needs_key' }))
    recent.touch(PATH, 'Household')
    expect(await openBookAt(PATH, deps)).toBeNull()
    expect(shell.state).toEqual({
      kind: 'unlock',
      target: { mode: 'desktop', path: PATH, name: 'Household' },
      next: null,
      reason: null,
      remembered: false,
    })
  })

  it('FEAT-UNLOCK-AC8: remembered_key_failed leads to unlock with the saved-passphrase reason', async () => {
    const { shell, deps } = setup(opens({ kind: 'needs_key' }, true))
    await openBookAt(PATH, deps)
    expect(shell.state).toMatchObject({
      kind: 'unlock',
      target: { mode: 'desktop', path: PATH, name: null },
      reason: 'remembered_failed',
    })
  })

  it('needs_migration leads to the migration screen with the backup name', async () => {
    const { shell, deps } = setup(
      opens({
        kind: 'needs_migration',
        format_version: 1,
        backup_file_name: 'Household.before-upgrade.kuducash',
      }),
    )
    await openBookAt(PATH, deps)
    expect(shell.state).toEqual({
      kind: 'migration',
      target: { mode: 'desktop', path: PATH, name: null },
      backupFileName: 'Household.before-upgrade.kuducash',
      formatVersion: 1,
    })
  })

  it('UX-APP-SHELL-AC2: in_use, wrong_key, not_found, not_a_kuducash_book, too_new, damaged come back as inline problems', async () => {
    const problems: OpenResultDto[] = [
      { kind: 'in_use' },
      { kind: 'wrong_key' },
      { kind: 'not_found' },
      { kind: 'not_a_kuducash_book' },
      { kind: 'too_new', format_version: 9 },
      { kind: 'damaged', problems: [], latest_backup: null },
    ]
    for (const result of problems) {
      setActivePinia(createPinia())
      const { shell, recent, deps } = setup(opens(result))
      expect(await openBookAt(PATH, deps)).toEqual(result)
      expect(shell.state.kind).toBe('start')
      expect(recent.books).toEqual([])
    }
  })
})

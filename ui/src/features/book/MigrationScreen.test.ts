import { cleanup, screen } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { KuduCashError } from '@/api/errors'
import type { MockHandlers } from '@/api/mock'
import { resetToasts } from '@/design-system/components/toast'
import { BOOK, mountShell, openBookHandlers, settle, stubLayout } from '@/test/shell'

const PATH = '/home/anna/Household.kuducash'
const BACKUP_NAME = 'Household.backup-20261205-143000-migration.kuducash'
const BACKUP = `/home/anna/${BACKUP_NAME}`

/** The migration screen for PATH, as after opening returned needs_migration. */
async function migration(mode: 'desktop' | 'web', over: MockHandlers = {}) {
  let opened = false
  const book = openBookHandlers()
  const shown: string[] = []
  const m = await mountShell({
    mode,
    webFile: null,
    platform: { showInFolder: (p) => shown.push(p) },
    handlers: {
      ...book,
      book_overview: (r) => {
        if (!opened || !book.book_overview) throw new KuduCashError('session.missing')
        return book.book_overview(r)
      },
      list_books: () => ({ books: [] }),
      cancel_migration: () => ({}),
      migrate_book: () => {
        opened = true
        return { kind: 'opened', book: { ...BOOK, name: 'Household' } }
      },
      ...over,
    },
  })
  const target =
    mode === 'desktop'
      ? ({ mode: 'desktop', path: PATH, name: null } as const)
      : ({ mode: 'web', file: 'Household.kuducash' } as const)
  m.shell.migrationFor(target, BACKUP_NAME, 1)
  await settle()
  return { ...m, shown }
}

describe('the migration screen', () => {
  let restore: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    sessionStorage.clear()
    restore = stubLayout()
  })
  afterEach(() => {
    cleanup()
    resetToasts()
    restore()
    vi.restoreAllMocks()
  })

  it('FEAT-BOOK-CREATE-AC15: shows the backup name and the older-versions warning; Cancel focused; Cancel returns to start', async () => {
    const { client, router, shell } = await migration('desktop')
    const dialog = screen.getByRole('alertdialog', { name: 'Upgrade this book' })
    expect(dialog.textContent).toContain(
      'This book was made with an older version of KuduCash. To open it, KuduCash needs to upgrade it.',
    )
    expect(screen.getByText(BACKUP_NAME).tagName).toBe('STRONG')
    expect(dialog.textContent).toContain(
      "After upgrading, older versions of KuduCash can't open this book.",
    )
    const describedBy = dialog.getAttribute('aria-describedby') ?? ''
    expect(document.getElementById(describedBy)?.textContent).toContain(BACKUP_NAME)
    const cancel = screen.getByRole('button', { name: 'Cancel' })
    expect(document.activeElement).toBe(cancel)
    await userEvent.click(cancel)
    await settle()
    expect(client.calls.some((c) => c.name === 'cancel_migration')).toBe(true)
    expect(client.calls.some((c) => c.name === 'migrate_book')).toBe(false)
    expect(shell.state.kind).toBe('start')
    expect(router.currentRoute.value.path).toBe('/start')
  })

  it('FEAT-BOOK-CREATE-AC16: success opens the book and adds it to the recent list', async () => {
    const { shell, router } = await migration('desktop')
    await userEvent.click(screen.getByRole('button', { name: 'Upgrade and open' }))
    await settle()
    expect(shell.state).toMatchObject({ kind: 'open', book: { name: 'Household' } })
    expect(router.currentRoute.value.path).toBe('/overview')
    expect(JSON.parse(localStorage.getItem('kuducash.recent.v1') ?? '[]')).toEqual([
      { path: PATH, name: 'Household' },
    ])
  })

  it('FEAT-BOOK-CREATE-AC16: failure shows the backup path; Show in folder; Copy details has no book data', async () => {
    const writeText = vi.fn(() => Promise.resolve())
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true })
    const { shell, shown } = await migration('desktop', {
      migrate_book: () => ({ kind: 'failed', backup: BACKUP }),
    })
    await userEvent.click(screen.getByRole('button', { name: 'Upgrade and open' }))
    await settle()
    expect(
      screen.getByText(
        `The upgrade didn't work. Your book wasn't changed, and the backup is at ${BACKUP}.`,
      ),
    ).toBeTruthy()
    expect(shell.state.kind).toBe('migration')
    await userEvent.click(screen.getByRole('button', { name: 'Show in folder' }))
    expect(shown).toEqual([BACKUP])
    await userEvent.click(screen.getByRole('button', { name: 'Copy details' }))
    await settle()
    const details = (writeText.mock.calls[0] as unknown as [string])[0]
    expect(details).toContain('storage.migration_failed')
    expect(details).toContain('Book format: 1')
    expect(details).toMatch(/KuduCash: \d+\.\d+\.\d+/)
    // No book data: no name, path, account, description or amount.
    for (const data of ['Household', '/home/anna', 'Checking', '1250'])
      expect(details).not.toContain(data)
  })

  it('FEAT-BOOK-CREATE 5.5: web migration hides Show in folder', async () => {
    await migration('web', { migrate_book: () => ({ kind: 'failed', backup: BACKUP_NAME }) })
    await userEvent.click(screen.getByRole('button', { name: 'Upgrade and open' }))
    await settle()
    expect(
      screen.getByText(new RegExp(`backup is at ${BACKUP_NAME.replaceAll('.', '\\.')}`)),
    ).toBeTruthy()
    expect(screen.queryByRole('button', { name: 'Show in folder' })).toBeNull()
    expect(screen.getByRole('button', { name: 'Copy details' })).toBeTruthy()
  })

  it('FEAT-BOOK-CREATE-AC19: migration screen has no forbidden term', async () => {
    await migration('desktop')
    const text = document.body.textContent.toLowerCase()
    for (const term of [
      'debit',
      'credit',
      'split',
      'ledger',
      'journal',
      'equity',
      'placeholder',
      'commodity',
    ])
      expect(text, term).not.toContain(term)
  })
})

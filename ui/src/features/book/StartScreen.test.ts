import { cleanup, fireEvent, screen } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { KuduCashError } from '@/api/errors'
import type { MockHandlers } from '@/api/mock'
import { resetToasts } from '@/design-system/components/toast'
import type { Platform } from '@/platform/platform'
import { RECENT_KEY } from '@/stores/recent'
import { BOOK, mountShell, openBookHandlers, settle, stubLayout } from '@/test/shell'

const HOUSEHOLD = '/home/anna/Bücher/Household.kuducash'
const OLD = '/media/usb/Old.kuducash'

/** A desktop window without a book; `drop` delivers files as the OS would. */
async function desktopStart(
  over: MockHandlers = {},
  chosen: string | null = null,
  platform: Partial<Platform> = {},
) {
  let drop: (paths: string[]) => void = () => undefined
  let opened = false
  const book = openBookHandlers()
  const handlers: MockHandlers = {
    ...book,
    book_overview: (r) => {
      if (!opened || !book.book_overview) throw new KuduCashError('session.missing')
      return book.book_overview(r)
    },
    book_files_exist: (r) => ({ exists: r.paths.map((p) => p !== OLD) }),
    request_open: () => ({ kind: 'here' }),
    open_book: () => {
      opened = true
      return { result: { kind: 'opened', book: BOOK }, remembered_key_failed: false }
    },
    ...over,
  }
  const m = await mountShell({
    mode: 'desktop',
    handlers,
    platform: {
      onFileDrop: (h) => {
        drop = h
        return () => undefined
      },
      chooseBookFile: () => Promise.resolve(chosen),
      ...platform,
    },
  })
  await settle()
  return {
    ...m,
    drop: (paths: string[]) => {
      drop(paths)
    },
  }
}

const recentList = () => screen.getByRole('listbox', { name: 'Recent books' })

describe('the start screen', () => {
  let restore: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    restore = stubLayout()
  })
  afterEach(() => {
    cleanup()
    resetToasts()
    restore()
  })

  it('UX-APP-SHELL-AC1: recent books listed by name with folder path; missing file shown unavailable', async () => {
    localStorage.setItem(
      RECENT_KEY,
      JSON.stringify([
        { path: HOUSEHOLD, name: 'Household' },
        { path: OLD, name: 'Old finances' },
      ]),
    )
    await desktopStart()
    const options = screen.getAllByRole('option')
    expect(options.map((o) => o.querySelector('.start__file')?.textContent)).toEqual([
      'Household',
      'Old finances',
    ])
    expect(options[0]?.textContent).toContain('/home/anna/Bücher')
    expect(options[1]?.getAttribute('aria-disabled')).toBe('true')
    expect(options[1]?.textContent).toContain("This file can't be found.")
    for (const name of ['Create a book', 'Open a book…', 'Import from GnuCash…'])
      expect(screen.getByRole('button', { name })).toBeTruthy()
  })

  it('opens a recent book with Enter; arrow keys move', async () => {
    localStorage.setItem(
      RECENT_KEY,
      JSON.stringify([
        { path: OLD, name: 'Old finances' },
        { path: HOUSEHOLD, name: 'Household' },
      ]),
    )
    const { client, shell } = await desktopStart()
    recentList().focus()
    await userEvent.keyboard('{Enter}')
    await settle()
    // The missing file isn't opened.
    expect(client.calls.some((c) => c.name === 'open_book')).toBe(false)
    await userEvent.keyboard('{ArrowDown}{Enter}')
    await settle()
    expect(client.calls.find((c) => c.name === 'open_book')?.request).toMatchObject({
      path: HOUSEHOLD,
    })
    expect(shell.state.kind).toBe('open')
  })

  it('FEAT-BOOK-CREATE-AC12: Remove from list removes the entry and calls no file operation', async () => {
    localStorage.setItem(
      RECENT_KEY,
      JSON.stringify([
        { path: HOUSEHOLD, name: 'Household' },
        { path: OLD, name: 'Old finances' },
      ]),
    )
    const { client } = await desktopStart()
    const before = client.calls.length
    const option = screen.getAllByRole('option')[1]!
    await fireEvent.contextMenu(option)
    await settle()
    await userEvent.click(screen.getByRole('menuitem', { name: 'Remove from list' }))
    await settle()
    expect(
      screen.getAllByRole('option').map((o) => o.querySelector('.start__file')?.textContent),
    ).toEqual(['Household'])
    expect(JSON.parse(localStorage.getItem(RECENT_KEY) ?? '[]')).toEqual([
      { path: HOUSEHOLD, name: 'Household' },
    ])
    const after = client.calls.slice(before).map((c) => c.name)
    expect(after.filter((n) => n !== 'book_files_exist')).toEqual([])
  })

  it('FEAT-BOOK-CREATE-AC14: dropping a .kuducash file opens it; a .csv shows the Import message', async () => {
    const { client, drop, shell } = await desktopStart({
      import_source_from_path: () => {
        throw new KuduCashError('import.not_a_gnucash_book')
      },
    })
    drop(['/home/anna/bank.csv'])
    await settle()
    expect(
      screen.getByText(
        "That's not a KuduCash book. To bring in data from GnuCash or your bank, use Import.",
      ),
    ).toBeTruthy()
    expect(client.calls.some((c) => c.name === 'open_book')).toBe(false)
    drop([HOUSEHOLD])
    await settle()
    expect(client.calls.find((c) => c.name === 'open_book')?.request).toMatchObject({
      path: HOUSEHOLD,
    })
    expect(shell.state.kind).toBe('open')
  })

  it('FEAT-IMPORT-GNUCASH-AC1: start screen opens step 1 (desktop: Choose file…)', async () => {
    let asked = 0
    const { router } = await desktopStart({}, null, {
      chooseImportFile: () => {
        asked += 1
        return Promise.resolve(null)
      },
    })
    await userEvent.click(screen.getByRole('button', { name: 'Import from GnuCash…' }))
    await settle()
    expect(router.currentRoute.value.path).toBe('/start/import')
    expect(screen.getByText('Step 1 of 4: Choose file')).toBeTruthy()
    await userEvent.click(screen.getByRole('button', { name: 'Choose file…' }))
    await settle()
    expect(asked).toBe(1)
    expect(screen.queryByLabelText('GnuCash file')).toBeNull()
  })

  it('FEAT-IMPORT-GNUCASH-AC1: start screen opens step 1 (web: an upload field)', async () => {
    const { router } = await mountShell({
      mode: 'web',
      webFile: null,
      handlers: {
        book_overview: () => {
          throw new KuduCashError('session.missing')
        },
        list_books: () => ({ books: [] }),
        server_info: () => ({
          show_book_list: true,
          unlock_allowed: true,
          idle_timeout_minutes: 15,
          session_max_hours: 1,
        }),
      },
    })
    await settle()
    await userEvent.click(screen.getByRole('button', { name: 'Import from GnuCash…' }))
    await settle()
    expect(router.currentRoute.value.path).toBe('/start/import')
    const input = screen.getByLabelText<HTMLInputElement>('GnuCash file')
    expect(input.type).toBe('file')
    expect(screen.queryByRole('button', { name: 'Choose file…' })).toBeNull()
  })

  it('FEAT-IMPORT-GNUCASH-AC1: a dropped GnuCash file opens step 2 with that file', async () => {
    const { client, drop, router } = await desktopStart({
      import_source_from_path: (r) => ({
        source: 'src-1',
        file_name: r.path.replace(/^.*\//, ''),
        format: 'gnucash_xml_compressed',
      }),
    })
    drop(['/home/anna/Household.gnucash'])
    await settle()
    expect(client.calls.find((c) => c.name === 'import_source_from_path')?.request).toEqual({
      path: '/home/anna/Household.gnucash',
    })
    expect(router.currentRoute.value.path).toBe('/start/import')
    expect(router.currentRoute.value.query.source).toBe('src-1')
    expect(client.calls.some((c) => c.name === 'open_book')).toBe(false)
  })

  it('FEAT-IMPORT-GNUCASH-AC1: a dropped PDF shows the FEAT-BOOK-CREATE 4.4 message', async () => {
    const { drop, router } = await desktopStart({
      import_source_from_path: () => {
        throw new KuduCashError('import.not_a_gnucash_book')
      },
    })
    drop(['/home/anna/statement.pdf'])
    await settle()
    expect(
      screen.getByText(
        "That's not a KuduCash book. To bring in data from GnuCash or your bank, use Import.",
      ),
    ).toBeTruthy()
    expect(router.currentRoute.value.path).toBe('/start')
  })

  it('UX-APP-SHELL-AC2: open problems appear inline on the start screen, no dialog', async () => {
    const problems: [NonNullable<MockHandlers['open_book']>, string][] = [
      [
        () => ({ result: { kind: 'in_use' }, remembered_key_failed: false }),
        'This book is open in another KuduCash window or on your KuduCash server. Close it there and try again.',
      ],
      [
        () => ({ result: { kind: 'too_new', format_version: 9 }, remembered_key_failed: false }),
        'This book was made with a newer version of KuduCash (format 9). Update KuduCash to open it.',
      ],
      [
        () => ({ result: { kind: 'not_found' }, remembered_key_failed: false }),
        "KuduCash can't find this book. It may have been moved or deleted. Choose it again from where it is now.",
      ],
      [
        () => ({
          result: { kind: 'damaged', problems: [], latest_backup: '/b/Household.backup.kuducash' },
          remembered_key_failed: false,
        }),
        "This book is damaged and can't be opened safely. Open the latest backup instead: /b/Household.backup.kuducash",
      ],
    ]
    for (const [open_book, text] of problems) {
      await desktopStart({ open_book }, HOUSEHOLD)
      await userEvent.click(screen.getByRole('button', { name: 'Open a book…' }))
      await settle()
      expect(screen.getByText(text)).toBeTruthy()
      expect(screen.queryByRole('dialog')).toBeNull()
      expect(screen.queryByRole('alertdialog')).toBeNull()
      cleanup()
    }
  })

  it('FEAT-BOOK-CREATE-AC17: needs_key then needs_migration shows unlock first, migration after', async () => {
    let unlocked = false
    const { router, shell } = await desktopStart(
      {
        keychain_available: () => ({ available: true }),
        open_book: (r) => {
          if (r.key === null && !unlocked) {
            unlocked = true
            return { result: { kind: 'needs_key' }, remembered_key_failed: false }
          }
          return {
            result: {
              kind: 'needs_migration',
              format_version: 1,
              backup_file_name: 'Household.backup-20261205-143000-migration.kuducash',
            },
            remembered_key_failed: false,
          }
        },
      },
      HOUSEHOLD,
    )
    await userEvent.click(screen.getByRole('button', { name: 'Open a book…' }))
    await settle()
    expect(router.currentRoute.value.path).toBe('/unlock')
    await userEvent.type(screen.getByLabelText('Passphrase'), 'glacier tulip mortar violin{Enter}')
    await settle()
    expect(shell.state).toMatchObject({ kind: 'migration', formatVersion: 1 })
    expect(router.currentRoute.value.path).toBe('/migration')
    expect(screen.getByText('Household.backup-20261205-143000-migration.kuducash')).toBeTruthy()
  })
})

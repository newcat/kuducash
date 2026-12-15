import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { KuduCashError } from '@/api/errors'
import type { ImportGnucashDto, ImportGnucashRequest } from '@/api/generated/types'
import type { MockHandlers } from '@/api/mock'
import { resetToasts } from '@/design-system/components/toast'
import { KEY, fillPassphrase } from '@/features/book/create/testing'
import { BOOK, mountShell, openBookHandlers, settle, stubLayout } from '@/test/shell'
import { aCheck, aProblem, aReport, blockedCheck } from './testing'

const STRONG = { score: 4, weak: false, warning: null, suggestions: [] }

function done(over: Partial<Extract<ImportGnucashDto, { kind: 'done' }>> = {}): ImportGnucashDto {
  return {
    kind: 'done',
    book: { ...BOOK, name: 'Household', encrypted: false },
    file_name: 'Household.kuducash',
    recovery_key: null,
    report: aReport({
      counts: { ...aReport().counts, transactions: 12412 },
      balances_checked: 87,
      imported_at: '2026-12-09T10:00:00Z',
    }),
    ...over,
  }
}

/** The import flow at step 2 with a ready check; `result` answers `import_gnucash`. */
async function flow(
  mode: 'desktop' | 'web',
  result: (r: ImportGnucashRequest) => ImportGnucashDto | Promise<ImportGnucashDto> = () => done(),
  over: MockHandlers = {},
) {
  let opened = false
  const book = openBookHandlers()
  const saved: { name: string; contents: string }[] = []
  const m = await mountShell({
    mode,
    webFile: null,
    path: '/start/import?source=s1',
    handlers: {
      ...book,
      book_overview: (r) => {
        if (!opened || !book.book_overview) throw new KuduCashError('session.missing')
        return book.book_overview(r)
      },
      list_books: () => ({ books: [] }),
      server_info: () => ({
        show_book_list: true,
        unlock_allowed: true,
        idle_timeout_minutes: 15,
        session_max_hours: 12,
      }),
      book_files_exist: (r) => ({ exists: r.paths.map(() => true) }),
      create_defaults: () => ({ folder: '/home/anna/Dokumente' }),
      preview_book_file: (r) => ({ file_name: `${r.name}.kuducash` }),
      keychain_available: () => ({ available: true }),
      estimate_passphrase: () => STRONG,
      import_check: () =>
        aCheck({ report: aReport({ suggested_name: 'Household', suggested_currency: 'CHF' }) }),
      import_progress: () => ({ phase: 'writing', done: 10, total: 40 }),
      import_items: () => ({ total: 0, items: [] }),
      discard_import_source: () => ({}),
      import_gnucash: async (r) => {
        const out = await result(r)
        if (out.kind === 'done') opened = true
        return out
      },
      ...over,
    },
    platform: {
      saveTextFile: (name, contents) => {
        saved.push({ name, contents })
        return Promise.resolve(true)
      },
    },
  })
  await settle()
  return { ...m, saved }
}

const cont = async () => {
  await userEvent.click(screen.getByRole('button', { name: 'Continue' }))
  await settle()
}
const importRequest = (client: { calls: { name: string; request: unknown }[] }) =>
  client.calls.find((c) => c.name === 'import_gnucash')?.request as ImportGnucashRequest | undefined

describe('import steps 3 and 4, the import and its result', () => {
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
  })

  it('FEAT-IMPORT-GNUCASH-AC24: step 3 defaults to the name and currency from the check', async () => {
    await flow('desktop')
    await cont()
    expect(screen.getByText('Step 3 of 4: Your book')).toBeTruthy()
    expect(screen.getByLabelText<HTMLInputElement>('Name').value).toBe('Household')
    expect(screen.getByRole<HTMLInputElement>('combobox').value).toContain('CHF')
  })

  it("FEAT-IMPORT-GNUCASH-AC25: desktop Don't protect sends no passphrase; the book is unencrypted", async () => {
    const { client } = await flow('desktop')
    await cont()
    await cont()
    expect(screen.getByText('Step 4 of 4: Protection')).toBeTruthy()
    await userEvent.click(screen.getByRole('radio', { name: "Don't protect this book" }))
    await userEvent.click(screen.getByRole('button', { name: 'Import' }))
    await settle()
    expect(importRequest(client)).toMatchObject({
      source: 's1',
      folder: '/home/anna/Dokumente',
      name: 'Household',
      default_currency: 'CHF',
      protection: { kind: 'none' },
      remember: false,
    })
    expect(importRequest(client)?.texts.labels).toHaveLength(7)
    expect(screen.queryByRole('heading', { name: 'Save your recovery key' })).toBeNull()
  })

  it('FEAT-IMPORT-GNUCASH-AC25: desktop with protection shows the recovery-key step after the import, before the result', async () => {
    const { client } = await flow('desktop', () =>
      done({ book: { ...BOOK, name: 'Household', encrypted: true }, recovery_key: KEY }),
    )
    await cont()
    await cont()
    await fillPassphrase()
    await userEvent.click(screen.getByRole('button', { name: 'Import' }))
    await settle()
    expect(importRequest(client)?.protection.kind).toBe('passphrase')
    const step = screen.getByRole('heading', { name: 'Save your recovery key' }).closest('section')!
    expect(screen.queryByText(/^Import finished/)).toBeNull()
    await userEvent.click(within(step).getByRole('button', { name: 'Skip for now' }))
    await settle()
    const skip = screen.queryByRole('button', { name: 'Skip anyway' })
    if (skip) await userEvent.click(skip)
    await settle()
    expect(screen.getByText(/^Import finished/)).toBeTruthy()
  })

  it("FEAT-IMPORT-GNUCASH-AC25: web has no Don't protect", async () => {
    await flow('web', () => done({ recovery_key: KEY }))
    await cont()
    await cont()
    expect(screen.queryByRole('radio', { name: "Don't protect this book" })).toBeNull()
    expect(
      screen.getByRole('radio', { name: 'Protect with a passphrase (recommended)' }),
    ).toBeTruthy()
  })

  it('FEAT-IMPORT-GNUCASH-AC21: the result reads the counts; Open book opens it on Overview', async () => {
    const { shell, router, saved } = await flow('desktop')
    await cont()
    await cont()
    await userEvent.click(screen.getByRole('radio', { name: "Don't protect this book" }))
    await userEvent.click(screen.getByRole('button', { name: 'Import' }))
    await settle()
    expect(
      screen.getByText(
        'Import finished: 12,412 transactions added. All 87 account balances match GnuCash.',
      ),
    ).toBeTruthy()
    await userEvent.click(screen.getByRole('button', { name: 'Save report…' }))
    await settle()
    expect(saved[0]?.name).toBe('Household-import-report.txt')
    expect(saved[0]?.contents).toContain('All 87 account balances match GnuCash.')
    await userEvent.click(screen.getByRole('button', { name: 'Open book' }))
    await settle()
    expect(shell.state.kind).toBe('open')
    expect(router.currentRoute.value.path).toBe('/overview')
    expect(JSON.parse(localStorage.getItem('kuducash.recent.v1') ?? '[]')).toEqual([
      expect.objectContaining({ path: '/home/anna/Dokumente/Household.kuducash' }),
    ])
  })

  it('FEAT-IMPORT-GNUCASH-AC21: an empty book reads 0 transactions', async () => {
    await flow('desktop', () =>
      done({
        report: aReport({
          counts: { ...aReport().counts, transactions: 0, first_date: null, last_date: null },
          balances_checked: 5,
        }),
      }),
    )
    await cont()
    await cont()
    await userEvent.click(screen.getByRole('radio', { name: "Don't protect this book" }))
    await userEvent.click(screen.getByRole('button', { name: 'Import' }))
    await settle()
    expect(
      screen.getByText(
        'Import finished: 0 transactions added. All 5 account balances match GnuCash.',
      ),
    ).toBeTruthy()
  })

  it('FEAT-IMPORT-GNUCASH-AC21: a mismatch shows the message and Save details… without amounts', async () => {
    const { saved } = await flow('desktop', () => ({
      kind: 'mismatch',
      accounts: [['Assets', 'Checking']],
      expected_transactions: 40,
      imported_transactions: 39,
    }))
    await cont()
    await cont()
    await userEvent.click(screen.getByRole('radio', { name: "Don't protect this book" }))
    await userEvent.click(screen.getByRole('button', { name: 'Import' }))
    await settle()
    expect(
      screen.getByText(
        "KuduCash made a mistake importing this book, so it didn't keep the result. Your GnuCash file is unchanged. Please report this problem.",
      ),
    ).toBeTruthy()
    await userEvent.click(screen.getByRole('button', { name: 'Save details…' }))
    await settle()
    const text = saved[0]?.contents ?? ''
    expect(text).toContain('Assets › Checking')
    expect(text).toContain('40')
    expect(text).toContain('39')
    expect(text).not.toMatch(/\d+\.\d\d/)
  })

  it('FEAT-IMPORT-GNUCASH-AC29: a blocked import result returns to step 2 with the new problem', async () => {
    const problems = [aProblem()]
    await flow('desktop', () => ({ kind: 'blocked', check: blockedCheck(problems) }), {
      import_items: () => ({
        total: 1,
        items: problems.map((problem) => ({ type: 'problem' as const, problem })),
      }),
    })
    await cont()
    await cont()
    await userEvent.click(screen.getByRole('radio', { name: "Don't protect this book" }))
    await userEvent.click(screen.getByRole('button', { name: 'Import' }))
    await settle()
    expect(screen.getByText('Step 2 of 4: Check')).toBeTruthy()
    expect(screen.getByText("This book can't be imported yet. Nothing was changed.")).toBeTruthy()
    expect(screen.getByText(/off by/)).toBeTruthy()
  })

  it('a cancelled import returns to step 4 with its message', async () => {
    await flow('desktop', () => {
      throw new KuduCashError('import.cancelled')
    })
    await cont()
    await cont()
    await userEvent.click(screen.getByRole('radio', { name: "Don't protect this book" }))
    await userEvent.click(screen.getByRole('button', { name: 'Import' }))
    await settle()
    expect(screen.getByText('Step 4 of 4: Protection')).toBeTruthy()
    expect(screen.getByText('The import was cancelled. Nothing was created.')).toBeTruthy()
  })

  it('FEAT-IMPORT-GNUCASH-AC31: every step and the result complete with the keyboard; the phase is in a live region', async () => {
    let release: () => void = () => undefined
    const gate = new Promise<void>((r) => (release = r))
    const { shell } = await flow('desktop', async () => {
      await gate
      return done()
    })
    // Step 2: Enter continues.
    screen.getByRole('button', { name: 'Continue' }).focus()
    await userEvent.keyboard('{Enter}')
    await settle()
    // Step 3: Enter in the name field continues.
    screen.getByLabelText('Name').focus()
    await userEvent.keyboard('{Enter}')
    await settle()
    expect(screen.getByText('Step 4 of 4: Protection')).toBeTruthy()
    // Step 4: choose with the arrow keys, then Enter on Import.
    screen.getByRole('radio', { name: 'Protect with a passphrase (recommended)' }).focus()
    await userEvent.keyboard('{ArrowDown}')
    screen.getByRole('button', { name: 'Import' }).focus()
    await userEvent.keyboard('{Enter}')
    // The first progress answer arrives after one poll interval.
    await vi.waitFor(
      () => {
        const live = document.querySelector('[aria-live="polite"].progress__phase')
        expect(live?.textContent).toBe('Writing your book')
      },
      { timeout: 5000, interval: 50 },
    )
    release()
    await settle()
    screen.getByRole('button', { name: 'Open book' }).focus()
    await userEvent.keyboard('{Enter}')
    await settle()
    expect(shell.state.kind).toBe('open')
  })
})

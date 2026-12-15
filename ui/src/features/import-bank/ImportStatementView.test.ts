import { cleanup, fireEvent, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { KuduCashError } from '@/api/errors'
import { resetToasts } from '@/design-system/components/toast'
import { mountShell, openBookHandlers, settle, stubLayout } from '@/test/shell'
import type {
  CsvColumnsDto,
  CsvLayoutDto,
  CsvPreviewDto,
  ImportBankFileDto,
} from '@/api/generated/types'
import { aLine, aSummary, anInfo, fakeStatement, review, statementHandlers } from './testing'

const PATH = '/home/me/Kontoauszug.xml'

let restore: () => void = () => undefined
beforeEach(() => {
  localStorage.clear()
  restore = stubLayout()
})
afterEach(() => {
  resetToasts()
  vi.useRealTimers()
  cleanup()
  restore()
})

/** The import view of `account` in a desktop window whose dialog returns PATH. */
async function desktop(
  over: Parameters<typeof statementHandlers>[0] = {},
  account = 'checking',
  extra: Parameters<typeof openBookHandlers>[0] = {},
) {
  const m = await mountShell({
    mode: 'desktop',
    path: `/accounts/${account}/import`,
    handlers: openBookHandlers({ ...statementHandlers(over), ...extra }),
    platform: { chooseStatementFile: () => Promise.resolve(PATH) },
  })
  await settle()
  return m
}

const choose = async () => {
  await userEvent.click(screen.getByRole('button', { name: 'Choose file…' }))
  await settle()
}
const fail = (code: string) => () => {
  throw new KuduCashError(code)
}

describe('the statement import view', () => {
  it('FEAT-IMPORT-BANK-AC1: web shows an upload field, desktop a Choose file button', async () => {
    const web = await mountShell({
      path: '/accounts/checking/import',
      handlers: openBookHandlers(statementHandlers()),
    })
    await settle()
    expect(screen.getByLabelText('Statement file')).toBeTruthy()
    expect(screen.queryByRole('button', { name: 'Choose file…' })).toBeNull()
    web.unmount()
    cleanup()
    await desktop()
    expect(screen.getByRole('button', { name: 'Choose file…' })).toBeTruthy()
    expect(screen.queryByLabelText('Statement file')).toBeNull()
  })

  it('FEAT-IMPORT-BANK-AC3: a file that is not a statement says what to choose, with no review', async () => {
    await desktop({ statement_source_from_path: fail('import.not_a_statement') })
    await choose()
    expect(
      screen.getByText(/KuduCash can't read this file\. Choose an OFX, QFX or CAMT\.053/),
    ).toBeTruthy()
    expect(screen.queryByText(/Ready to import/)).toBeNull()
  })

  it('FEAT-IMPORT-BANK-AC3: an unreadable statement says it may be damaged', async () => {
    await desktop({ statement_open: fail('import.unreadable') })
    await choose()
    expect(screen.getByText("This statement couldn't be read. It may be damaged.")).toBeTruthy()
    expect(screen.queryByText(/Ready to import/)).toBeNull()
    // Choose another file goes back to the choice.
    await userEvent.click(screen.getByRole('button', { name: 'Choose another file' }))
    expect(screen.getByRole('button', { name: 'Choose file…' })).toBeTruthy()
  })

  it('a file that is too large says to choose a smaller statement', async () => {
    await desktop({ statement_open: fail('import.too_large') })
    await choose()
    expect(screen.getByText(/too large to import\. Choose a smaller statement/)).toBeTruthy()
  })

  it('a readable statement opens its review for the target account', async () => {
    const m = await desktop({ statement_open: () => review({ ready: 3 }) })
    await choose()
    expect(screen.getByText('Ready to import: 3')).toBeTruthy()
    const open = m.client.calls.find((c) => c.name === 'statement_open')
    expect(open?.request).toMatchObject({
      source: 's1',
      account: 'checking',
      statement: null,
      keep_account: false,
    })
  })

  it('FEAT-IMPORT-BANK-AC9: the wrong currency message names both currencies and offers another account', async () => {
    await desktop({
      statement_open: () => ({ kind: 'wrong_currency', statement: 'USD', account: 'EUR' }),
    })
    await choose()
    expect(
      screen.getByText(
        'This statement is in USD, but Checking is in EUR. Choose an account in USD.',
      ),
    ).toBeTruthy()
    await userEvent.click(screen.getByRole('button', { name: 'Choose another account' }))
    await settle()
    // No account in the book is in USD, so the dialog says so instead of listing any.
    expect(document.querySelector('[role="dialog"]')?.textContent).toContain('Import a statement')
  })

  it('FEAT-IMPORT-BANK-AC10: the picker lists identifier, currency, dates and lines; picking reads that statement', async () => {
    const calls: unknown[] = []
    const m = await desktop({
      statement_open: (r) => {
        calls.push(r)
        return r.statement === null
          ? {
              kind: 'choose',
              statements: [
                anInfo(),
                anInfo({ index: 1, account_ref: 'DE02120300000000202051', lines: 1 }),
              ],
            }
          : review()
      },
    })
    await choose()
    const list = screen.getByRole('list', { name: 'Statements in this file' })
    const items = within(list).getAllByRole('listitem')
    expect(items).toHaveLength(2)
    expect(items[0]?.textContent).toContain('DE89370400440532013000')
    expect(items[0]?.textContent).toContain('EUR')
    expect(items[0]?.textContent).toContain('12 lines')
    expect(items[1]?.textContent).toContain('1 line')
    await userEvent.click(within(items[1]!).getByRole('button', { name: 'Choose' }))
    await settle()
    expect(calls[1]).toMatchObject({ source: 's1', statement: 1 })
    expect(m.client.calls.some((c) => c.name === 'discard_statement_source')).toBe(false)
  })

  it('FEAT-IMPORT-BANK-AC11: a remembered account is proposed with Use and Keep', async () => {
    const calls: { account: string; keep_account: boolean }[] = []
    await desktop(
      {
        statement_open: (r) => {
          calls.push({ account: r.account, keep_account: r.keep_account })
          return calls.length === 1 ? { kind: 'propose_account', account: 'checking' } : review()
        },
      },
      'savings',
    )
    await choose()
    expect(screen.getByText('This statement is for Checking.')).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Use Checking' })).toBeTruthy()
    await userEvent.click(screen.getByRole('button', { name: 'Keep Savings' }))
    await settle()
    expect(calls[1]).toEqual({ account: 'savings', keep_account: true })
  })

  it('FEAT-IMPORT-BANK-AC11: Use switches the target to the proposed account', async () => {
    const calls: { account: string; keep_account: boolean }[] = []
    await desktop(
      {
        statement_open: (r) => {
          calls.push({ account: r.account, keep_account: r.keep_account })
          return calls.length === 1 ? { kind: 'propose_account', account: 'checking' } : review()
        },
      },
      'savings',
    )
    await choose()
    await userEvent.click(screen.getByRole('button', { name: 'Use Checking' }))
    await settle()
    expect(calls[1]).toEqual({ account: 'checking', keep_account: false })
  })

  it('an empty statement and one that is all imported say so', async () => {
    await desktop({ statement_open: () => review({ lines: 0, new: 0, matches: 0 }) })
    await choose()
    expect(screen.getByText('This statement has no transactions.')).toBeTruthy()
    cleanup()
    await desktop({
      statement_open: () => review({ lines: 4, new: 0, matches: 0, already_imported: 4 }),
    })
    await choose()
    expect(screen.getByText('Everything in this statement is already in Checking.')).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Choose another file' })).toBeTruthy()
  })

  it('progress_after_300ms_with_cancel', async () => {
    let finish: (v: ReturnType<typeof review>) => void = () => undefined
    const m = await desktop({
      statement_open: () =>
        new Promise((resolve) => {
          finish = resolve
        }),
    })
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    await fireEvent.click(screen.getByRole('button', { name: 'Choose file…' }))
    await vi.advanceTimersByTimeAsync(0)
    expect(screen.queryByRole('progressbar')).toBeNull()
    await vi.advanceTimersByTimeAsync(299)
    expect(screen.queryByRole('progressbar')).toBeNull()
    await vi.advanceTimersByTimeAsync(2)
    expect(screen.getByRole('progressbar')).toBeTruthy()
    expect(screen.getByText('Reading the statement')).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Cancel' }))
    expect(m.client.calls.some((c) => c.name === 'cancel_statement')).toBe(true)
    finish(review({ ready: 1 }))
    await vi.advanceTimersByTimeAsync(0)
  })

  it('leaving the view discards the statement source', async () => {
    const m = await desktop()
    await choose()
    expect(screen.getByText(/Ready to import/)).toBeTruthy()
    await m.router.push('/overview')
    await settle()
    expect(
      m.client.calls.filter((c) => c.name === 'discard_statement_source').map((c) => c.request),
    ).toEqual([{ source: 's1' }])
  })

  it('a dropped file in the query is read right away', async () => {
    const direct = await mountShell({
      mode: 'desktop',
      path: '/accounts/checking/import?source=s9',
      handlers: openBookHandlers(statementHandlers({ statement_open: () => review({ ready: 2 }) })),
    })
    await settle()
    expect(screen.getByText('Ready to import: 2')).toBeTruthy()
    expect(direct.client.calls.find((c) => c.name === 'statement_open')?.request).toMatchObject({
      source: 's9',
    })
  })

  /** A review of five categorised lines whose import answers `answer`. */
  async function reviewing(answer: ImportBankFileDto | ((n: number) => ImportBankFileDto)) {
    const fake = fakeStatement(
      [0, 1, 2, 3, 4].map((id) => aLine({ id, description: `Shop ${String(id)}` })),
    )
    let calls = 0
    const m = await desktop(
      {
        statement_open: () => ({ kind: 'review', summary: fake.summary(), csv: null }),
        ...fake.handlers,
        import_bank_file: () => (typeof answer === 'function' ? answer(++calls) : answer),
      },
      'checking',
      { undo: () => ({}) as never },
    )
    await choose()
    return { ...m, fake }
  }
  /** Gives the first line a category through the table's keys. */
  async function categorise() {
    const row = within(screen.getByRole('grid', { name: 'Statement lines' }))
      .getAllByRole('row')
      .find((r) => r.textContent.includes('Shop 0'))!
    await userEvent.click(within(row).getAllByRole('gridcell')[1]!)
    await userEvent.keyboard('k')
    await settle()
    const dialog = screen.getByRole('dialog')
    const box = within(dialog).getByRole('combobox', { name: 'Category' })
    await userEvent.click(box)
    await userEvent.type(box, 'Groceries')
    await userEvent.click(await screen.findByRole('option', { name: /Groceries/ }))
    await userEvent.click(within(dialog).getByRole('button', { name: 'Set category' }))
    await settle()
  }
  const importReady = async () => {
    await userEvent.click(screen.getByRole('button', { name: 'Import ready lines' }))
    await settle()
  }
  const done = (over: Partial<Extract<ImportBankFileDto, { kind: 'done' }>> = {}) =>
    ({
      kind: 'done',
      added: 3,
      matched: 1,
      left: 2,
      summary: aSummary({ lines: 2, new: 2, ready: 0 }),
      ...over,
    }) as ImportBankFileDto

  it('FEAT-IMPORT-BANK-AC13: after the import the result offers Continue reviewing (2 left)', async () => {
    const { client } = await reviewing(done())
    await categorise()
    await importReady()
    expect(client.calls.filter((c) => c.name === 'import_bank_file').map((c) => c.request)).toEqual(
      [{ source: 's1' }],
    )
    expect(
      screen.getAllByText('Import finished: 3 transactions added, 1 matched.').length,
    ).toBeGreaterThan(0)
    expect(screen.getByRole('button', { name: 'Show in register' })).toBeTruthy()
    await userEvent.click(screen.getByRole('button', { name: 'Continue reviewing (2 left)' }))
    await settle()
    expect(screen.getByText('Ready to import: 0')).toBeTruthy()
    expect(screen.getByRole('grid', { name: 'Statement lines' })).toBeTruthy()
  })

  it('FEAT-IMPORT-BANK-AC13: with no lines left, Show in register opens the account', async () => {
    const m = await reviewing(done({ left: 0 }))
    await categorise()
    await importReady()
    expect(screen.queryByRole('button', { name: /Continue reviewing/ })).toBeNull()
    await userEvent.click(screen.getByRole('button', { name: 'Show in register' }))
    await settle()
    expect(m.router.currentRoute.value.path).toBe('/accounts/checking')
  })

  it('FEAT-IMPORT-BANK-AC23: Undo in the result toast undoes the import once', async () => {
    const { client } = await reviewing(done())
    await categorise()
    await importReady()
    const toast = document.querySelector<HTMLElement>('.k-toast')!
    await userEvent.click(within(toast).getByRole('button', { name: 'Undo' }))
    await settle()
    expect(client.calls.filter((c) => c.name === 'undo')).toHaveLength(1)
  })

  it('FEAT-IMPORT-BANK-AC24: a changed account is said and the lines are checked again', async () => {
    const { client } = await reviewing({
      kind: 'changed',
      summary: aSummary({ lines: 5, new: 5, ready: 1 }),
    })
    await categorise()
    const before = client.calls.filter((c) => c.name === 'statement_lines').length
    await importReady()
    expect(
      screen.getByText(
        'Checking changed while you were reviewing. KuduCash checked the statement again.',
      ),
    ).toBeTruthy()
    expect(screen.getByText('Ready to import: 1')).toBeTruthy()
    expect(client.calls.filter((c) => c.name === 'statement_lines').length).toBeGreaterThan(before)
    expect(screen.getByRole('grid', { name: 'Statement lines' })).toBeTruthy()
  })

  it('FEAT-IMPORT-BANK-AC26: leaving with decisions asks first; Keep working stays, Discard leaves and drops the source', async () => {
    const m = await reviewing(done())
    await categorise()
    const leave = m.router.push('/overview')
    await settle()
    const ask = screen.getByRole('dialog')
    expect(within(ask).getByText('Discard this import?')).toBeTruthy()
    expect(within(ask).getByText('The categories you chose will be lost.')).toBeTruthy()
    await userEvent.click(within(ask).getByRole('button', { name: 'Keep working' }))
    await settle()
    await leave
    expect(m.router.currentRoute.value.path).toBe('/accounts/checking/import')
    expect(m.client.calls.some((c) => c.name === 'discard_statement_source')).toBe(false)

    const again = m.router.push('/overview')
    await settle()
    await userEvent.click(
      within(screen.getByRole('dialog')).getByRole('button', { name: 'Discard' }),
    )
    await settle()
    await again
    expect(m.router.currentRoute.value.path).toBe('/overview')
    expect(
      m.client.calls.filter((c) => c.name === 'discard_statement_source').map((c) => c.request),
    ).toEqual([{ source: 's1' }])
  })

  it('FEAT-IMPORT-BANK-AC26: after a partial import, decisions still left (a skip) ask before leaving', async () => {
    const m = await reviewing(
      done({ summary: aSummary({ lines: 2, new: 1, skipped: 1, ready: 0, decisions: 1 }) }),
    )
    await categorise()
    await importReady()
    await userEvent.click(screen.getByRole('button', { name: 'Continue reviewing (2 left)' }))
    await settle()
    const leave = m.router.push('/overview')
    await settle()
    expect(within(screen.getByRole('dialog')).getByText('Discard this import?')).toBeTruthy()
    await userEvent.click(
      within(screen.getByRole('dialog')).getByRole('button', { name: 'Keep working' }),
    )
    await settle()
    await leave
    expect(m.router.currentRoute.value.path).toBe('/accounts/checking/import')
  })

  it('FEAT-IMPORT-BANK-AC26: after an import that leaves no decisions, leaving asks nothing', async () => {
    const m = await reviewing(done())
    await categorise()
    await importReady()
    await userEvent.click(screen.getByRole('button', { name: 'Continue reviewing (2 left)' }))
    await settle()
    await m.router.push('/overview')
    await settle()
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(m.router.currentRoute.value.path).toBe('/overview')
  })

  it('no_leave_question_without_decisions (FEAT-IMPORT-BANK-AC26)', async () => {
    const m = await reviewing(done())
    await m.router.push('/overview')
    await settle()
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(m.router.currentRoute.value.path).toBe('/overview')
  })

  it('Import ready lines is disabled while the connection is lost (web mode)', async () => {
    const { connection } = await import('@/stores/connection').then((m) => ({
      connection: m.useConnectionStore,
    }))
    await reviewing(done())
    await categorise()
    connection().online = false
    await settle()
    expect(
      screen.getByRole<HTMLButtonElement>('button', { name: 'Import ready lines' }).disabled,
    ).toBe(true)
  })

  describe('CSV files (FEAT-IMPORT-CSV)', () => {
    const layout = (over: Partial<CsvLayoutDto> = {}): CsvLayoutDto => ({
      encoding: 'windows1252',
      separator: 'semicolon',
      skip_top: 4,
      skip_bottom: 0,
      header: true,
      roles: ['date', 'description', 'payment_text', 'amount', 'balance'],
      header_texts: ['Buchungstag', 'Empfänger', 'Verwendungszweck', 'Betrag', 'Saldo'],
      reverse_signs: false,
      direction_in: '',
      direction_out: '',
      date_format: 'dmy_dot',
      decimal: 'comma',
      ...over,
    })
    const preview = (over: Partial<CsvPreviewDto> = {}): CsvPreviewDto => ({
      columns: ['Buchungstag', 'Empfänger', 'Verwendungszweck', 'Betrag', 'Saldo'],
      rows: [['03.11.2026', 'REWE', 'REWE SAGT DANKE 4711', '-42,50', '1.234,56']],
      results: [],
      total: 8,
      problems: 0,
      missing: null,
      ...over,
    })
    const columns = (over: Partial<CsvColumnsDto> = {}): CsvColumnsDto => ({
      layout: layout({ roles: ['ignore', 'ignore', 'ignore', 'ignore', 'ignore'] }),
      looks_different: false,
      date_ambiguous: false,
      preview: preview({ missing: 'date' }),
      ...over,
    })
    const csvOf = (request: unknown) =>
      (request as { csv: { layout: CsvLayoutDto | null; hints: { decimal: string } } }).csv

    it('FEAT-IMPORT-CSV-AC3: Continue reads the file with the layout and the review follows', async () => {
      const opens: unknown[] = []
      const { client } = await desktop({
        statement_open: (r) => {
          opens.push(r)
          return csvOf(r).layout === null
            ? { kind: 'csv_columns', columns: columns() }
            : {
                kind: 'review',
                summary: aSummary({
                  lines: 8,
                  new: 8,
                  closing: { date: '2026-11-30', statement: '1234.56', after_import: '1234.56' },
                }),
                csv: { layout: csvOf(r).layout as CsvLayoutDto, saved: false },
              }
        },
        statement_csv_preview: () => preview(),
        statement_lines: () => ({
          total: 0,
          offset: 0,
          counts: {
            all: 0,
            needs_category: 0,
            suggested: 0,
            matches: 0,
            already_imported: 0,
            skipped: 0,
            problems: 0,
          },
          rows: [],
        }),
      })
      await choose()
      expect(screen.getByRole('region', { name: 'Columns' })).toBeTruthy()
      // The first read goes without a layout, with the hints of the user's formats.
      expect(csvOf(opens[0]).layout).toBeNull()
      expect(csvOf(opens[0]).hints.decimal).toBe('point')

      await userEvent.click(screen.getByRole('combobox', { name: 'Role of Buchungstag' }))
      await userEvent.click(await screen.findByRole('option', { name: 'Date' }))
      await settle()
      await userEvent.click(screen.getByRole('button', { name: 'Continue' }))
      await settle()
      expect(opens).toHaveLength(2)
      expect(csvOf(opens[1]).layout?.roles[0]).toBe('date')
      expect(screen.getByText(/The statement says €1,234\.56 on Nov 30, 2026\./)).toBeTruthy()
      expect(client.calls.some((c) => c.name === 'statement_csv_preview')).toBe(true)
    })

    const savedReview = () => ({
      kind: 'review' as const,
      summary: aSummary({ lines: 8, new: 8 }),
      csv: { layout: layout(), saved: true },
    })

    it('FEAT-IMPORT-CSV-AC13: a saved layout goes to the review, and Change columns opens the step with it', async () => {
      await desktop({
        statement_open: savedReview,
        statement_csv_preview: () => preview(),
        statement_lines: () => ({
          total: 0,
          offset: 0,
          counts: {
            all: 0,
            needs_category: 0,
            suggested: 0,
            matches: 0,
            already_imported: 0,
            skipped: 0,
            problems: 0,
          },
          rows: [],
        }),
      })
      await choose()
      expect(screen.getByText('Read with the saved layout for Checking.')).toBeTruthy()
      await userEvent.click(screen.getByRole('button', { name: 'Change columns…' }))
      await settle()
      expect(screen.getByRole('combobox', { name: 'Role of Betrag' }).textContent).toContain(
        'Amount',
      )
      // Not the "looks different" notice: nothing changed in the file.
      expect(screen.queryByText(/looks different/)).toBeNull()
    })

    it('FEAT-IMPORT-CSV-AC14: a file that looks different says so in the Columns step', async () => {
      await desktop({
        statement_open: () => ({
          kind: 'csv_columns',
          columns: columns({ looks_different: true, layout: layout() }),
        }),
      })
      await choose()
      expect(
        screen.getByText('This file looks different from the last one for Checking.'),
      ).toBeTruthy()
    })

    it('back_returns_to_columns_with_layout: Back from a CSV review shows the layout it was read with', async () => {
      const used = layout({ roles: ['date', 'ignore', 'ignore', 'amount', 'ignore'] })
      let previewed: unknown = null
      await desktop({
        statement_open: () => ({
          kind: 'review',
          summary: aSummary({ lines: 8, new: 8 }),
          csv: { layout: used, saved: false },
        }),
        statement_csv_preview: (r) => {
          previewed = r
          return preview()
        },
        statement_lines: () => ({
          total: 0,
          offset: 0,
          counts: {
            all: 0,
            needs_category: 0,
            suggested: 0,
            matches: 0,
            already_imported: 0,
            skipped: 0,
            problems: 0,
          },
          rows: [],
        }),
      })
      await choose()
      expect(screen.queryByText(/Read with the saved layout/)).toBeNull()
      await userEvent.click(screen.getByRole('button', { name: 'Back' }))
      await settle()
      expect(previewed).toMatchObject({ source: 's1', layout: used })
      expect(screen.getByRole('combobox', { name: 'Role of Betrag' }).textContent).toContain(
        'Amount',
      )
    })

    it('ofx_flow_unchanged: an OFX review shows neither Back nor a layout banner', async () => {
      await desktop({ statement_open: () => review({ ready: 2 }) })
      await choose()
      expect(screen.getByText('Ready to import: 2')).toBeTruthy()
      expect(screen.queryByRole('button', { name: 'Back' })).toBeNull()
      expect(screen.queryByText(/saved layout/)).toBeNull()
    })
  })
})

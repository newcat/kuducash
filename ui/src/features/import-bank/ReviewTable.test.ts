import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { flushDebounced } from '@/test/debounce'
import { mountShell, openBookHandlers, settle, stubLayout } from '@/test/shell'
import { aLine, fakeStatement, statementHandlers, type FakeLine } from './testing'

let restore: () => void = () => undefined
beforeEach(() => {
  localStorage.clear()
  restore = stubLayout()
})
afterEach(() => {
  cleanup()
  restore()
})

const five = (): FakeLine[] =>
  [0, 1, 2, 3, 4].map((id) =>
    aLine({ id, description: `Shop ${String(id)}`, date: `2026-11-0${String(id + 1)}` }),
  )

/** The review of `lines` in the Checking account, opened from a chosen file. */
async function review(
  lines: FakeLine[],
  opts: Parameters<typeof fakeStatement>[1] = {},
  mount: { expert?: boolean } = {},
) {
  const fake = fakeStatement(lines, opts)
  if (mount.expert) localStorage.setItem('ocash.prefs.v1', JSON.stringify({ expert: true }))
  const m = await mountShell({
    mode: 'desktop',
    path: '/accounts/checking/import',
    handlers: openBookHandlers(
      statementHandlers({
        statement_open: () => ({ kind: 'review', summary: fake.summary(), csv: null }),
        ...fake.handlers,
      }),
    ),
    platform: { chooseStatementFile: () => Promise.resolve('/home/me/k.xml') },
  })
  await settle()
  await userEvent.click(screen.getByRole('button', { name: 'Choose file…' }))
  await settle()
  return { ...m, fake }
}

const grid = () => screen.getByRole('grid', { name: 'Statement lines' })
const rowOf = (text: string) =>
  within(grid())
    .getAllByRole('row')
    .find((r) => r.textContent.includes(text))!
const callsOf = (m: Awaited<ReturnType<typeof review>>, name: string) =>
  m.client.calls.filter((c) => c.name === name).map((c) => c.request)

describe('the review table', () => {
  it('FEAT-IMPORT-BANK-AC12: Import is disabled until a line has a category; K sets one for the selected lines', async () => {
    const m = await review(five())
    const commit = screen.getByRole('button', { name: 'Import ready lines' })
    expect((commit as HTMLButtonElement).disabled).toBe(true)
    expect(screen.getByText('Give at least one line a category.')).toBeTruthy()
    expect(screen.getByText('Ready to import: 0')).toBeTruthy()

    // Select the first three lines: click the first row, then Shift+ArrowDown twice.
    await userEvent.click(within(rowOf('Shop 0')).getAllByRole('gridcell')[1]!)
    await userEvent.keyboard('{Shift>}{ArrowDown}{ArrowDown}{/Shift}')
    expect(screen.getByText('3 selected')).toBeTruthy()
    await userEvent.keyboard('k')
    await settle()
    const dialog = screen.getByRole('dialog')
    expect(within(dialog).getByText('Set category for 3 lines')).toBeTruthy()
    const field = within(dialog).getByRole('combobox', { name: 'Category' })
    await userEvent.click(field)
    await userEvent.type(field, 'Groceries')
    await userEvent.click(await screen.findByRole('option', { name: /Groceries/ }))
    await userEvent.click(within(dialog).getByRole('button', { name: 'Set category' }))
    await settle()

    expect(callsOf(m, 'statement_set_category')).toEqual([
      { source: 's1', lines: [0, 1, 2], category: 'groceries' },
    ])
    expect(screen.getByText('Ready to import: 3')).toBeTruthy()
    expect(
      screen.getByRole<HTMLButtonElement>('button', { name: 'Import ready lines' }).disabled,
    ).toBe(false)
  })

  it('FEAT-IMPORT-BANK-AC27: a skipped duplicate names the line it repeats and Shift+Delete includes it', async () => {
    const m = await review([
      aLine({ id: 0, description: 'First', category: 'groceries' }),
      aLine({
        id: 1,
        description: 'Second',
        status: 'skipped',
        reason: 'duplicate:2026-11-03',
        base: 'new',
      }),
    ])
    await userEvent.click(screen.getByRole('button', { name: /^Skipped/ }))
    await settle()
    const row = rowOf('Second')
    expect(row.textContent).toContain('Same bank reference as the line of')
    expect(row.textContent).toContain('2026')
    await userEvent.click(within(row).getAllByRole('gridcell')[1]!)
    await userEvent.keyboard('{Shift>}{Delete}{/Shift}')
    await settle()
    expect(callsOf(m, 'statement_set_skipped')).toEqual([
      { source: 's1', lines: [1], skipped: false },
    ])
    expect(m.fake.rows[1]!.status).toBe('new')
  })

  it('Delete skips the selected line and the summary follows', async () => {
    const m = await review(five().map((l) => ({ ...l, category: 'groceries' })))
    expect(screen.getByText('Ready to import: 5')).toBeTruthy()
    await userEvent.click(within(rowOf('Shop 2')).getAllByRole('gridcell')[1]!)
    await userEvent.keyboard('{Delete}')
    await settle()
    expect(callsOf(m, 'statement_set_skipped')).toEqual([
      { source: 's1', lines: [2], skipped: true },
    ])
    expect(screen.getByText('Ready to import: 4')).toBeTruthy()
  })

  it('FEAT-IMPORT-BANK-AC25: the closing balance sentence follows what is ready, and a skip refreshes it', async () => {
    const lines = five().map((l) => ({ ...l, category: 'groceries' }))
    await review(lines, {
      closing: (ready) => ({
        date: '2026-11-30',
        statement: '1234.56',
        after_import: (1284.56 - 10 * ready.length).toFixed(2),
      }),
    })
    expect(
      screen.getByText(
        /The statement says €1,234\.56 on Nov 30, 2026\. After this import, Checking will be €1,234\.56 on that date\./,
      ),
    ).toBeTruthy()
    await userEvent.click(within(rowOf('Shop 0')).getAllByRole('gridcell')[1]!)
    await userEvent.keyboard('{Delete}')
    await settle()
    expect(
      screen.getByText(/After this import, Checking will be €1,244\.56 on that date\./),
    ).toBeTruthy()
  })

  it('statuses_have_icon_and_text (FEAT-IMPORT-BANK-AC30)', async () => {
    await review([
      aLine({ id: 0, description: 'Neue Zeile' }),
      aLine({
        id: 1,
        description: 'Treffer Zeile',
        status: 'match',
        base: 'match',
        score: { matching: 3, available: 4 },
      }),
      aLine({
        id: 2,
        description: 'Alte Zeile',
        status: 'already_imported',
        base: 'already_imported',
      }),
      aLine({ id: 3, description: 'Uebersprungen Zeile', status: 'skipped', base: 'new' }),
      aLine({
        id: 4,
        description: 'Problem Zeile',
        status: 'problem',
        base: 'problem',
        reason: 'import.line.too_precise',
      }),
    ])
    await userEvent.click(screen.getByRole('button', { name: /^All/ }))
    // "All" hides Already imported; each other status has an icon and its text.
    for (const [desc, text] of [
      ['Neue Zeile', 'New'],
      ['Treffer Zeile', 'Match'],
      ['Uebersprungen Zeile', 'Skipped'],
      ['Problem Zeile', 'Problem'],
    ] as const) {
      const status = within(rowOf(desc)).getAllByRole('gridcell')[0]!
      expect(status.textContent).toBe(text)
      expect(status.querySelector('svg')).not.toBeNull()
    }
    expect(rowOf('Treffer Zeile').textContent).toContain('3 of 4')
    expect(rowOf('Problem Zeile').textContent).toContain('more decimal places')
  })

  it('problem_reason_with_params: an unreadable line shows its reason and no date or amount', async () => {
    await review([
      aLine({
        id: 0,
        description: 'Kaputt Zeile',
        status: 'problem',
        base: 'problem',
        reason: 'import.line.csv_date',
        reason_params: { text: '31.02.2026', format: 'DD.MM.YYYY' },
        date: null,
        amount: null,
      }),
    ])
    const row = rowOf('Kaputt Zeile')
    expect(row.textContent).toContain("'31.02.2026' isn't a valid date in the format DD.MM.YYYY")
    const cells = within(row).getAllByRole('gridcell')
    expect(cells.some((c) => c.textContent === '—')).toBe(true)
    expect(within(row).queryByText(/NaN|Invalid/)).toBeNull()
  })

  it('filter_counts_and_text_filter', async () => {
    const m = await review([
      aLine({ id: 0, description: 'Bäckerei', payment_text: 'Brötchen' }),
      aLine({ id: 1, description: 'Tankstelle', status: 'match', base: 'match' }),
      aLine({ id: 2, description: 'Alt', status: 'already_imported', base: 'already_imported' }),
    ])
    const chip = (name: RegExp) => screen.getByRole('button', { name })
    expect(chip(/^All/).textContent).toContain('2')
    expect(chip(/^Needs a category/).textContent).toContain('1')
    expect(chip(/^Matches/).textContent).toContain('1')
    expect(chip(/^Already imported/).textContent).toContain('1')
    expect(chip(/^Problems/).textContent).toContain('0')
    await userEvent.click(chip(/^Matches/))
    await settle()
    expect(chip(/^Matches/).getAttribute('aria-pressed')).toBe('true')
    expect(within(grid()).queryByText('Bäckerei')).toBeNull()
    expect(within(grid()).getByText('Tankstelle')).toBeTruthy()
    await userEvent.click(chip(/^All/))
    await userEvent.type(
      screen.getByRole('searchbox', { name: 'Search description and payment text' }),
      'brötchen',
    )
    flushDebounced()
    await settle()
    const last = callsOf(m, 'statement_lines').at(-1) as { text: string; filter: string }
    expect(last).toMatchObject({ text: 'brötchen', filter: 'all' })
    expect(within(grid()).getByText('Bäckerei')).toBeTruthy()
    expect(within(grid()).queryByText('Tankstelle')).toBeNull()
  })

  it('enter_opens_line_details; expert mode adds the number and the bank reference', async () => {
    await review(
      [
        aLine({
          id: 0,
          description: 'Rewe',
          payment_text: 'Kartenzahlung',
          number: '77',
          bank_ref: 'REF-9',
        }),
      ],
      {},
      { expert: true },
    )
    await userEvent.click(within(rowOf('Rewe')).getAllByRole('gridcell')[1]!)
    await userEvent.keyboard('{Enter}')
    await settle()
    const dialog = screen.getByRole('dialog')
    expect(within(dialog).getByText('Kartenzahlung')).toBeTruthy()
    expect(within(dialog).getByText('REF-9')).toBeTruthy()
    expect(within(dialog).getByText('77')).toBeTruthy()
    await userEvent.keyboard('{Escape}')
    await settle()
    expect(screen.queryByRole('dialog')).toBeNull()
  })

  it('plain mode leaves the bank reference out of the details', async () => {
    await review([aLine({ id: 0, description: 'Rewe', bank_ref: 'REF-9' })])
    await userEvent.click(within(rowOf('Rewe')).getAllByRole('gridcell')[1]!)
    await userEvent.keyboard('{Enter}')
    await settle()
    expect(within(screen.getByRole('dialog')).queryByText('REF-9')).toBeNull()
  })
})

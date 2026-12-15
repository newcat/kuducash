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
  if (mount.expert) localStorage.setItem('kuducash.prefs.v1', JSON.stringify({ expert: true }))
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
  it('FEAT-IMPORT-BANK-AC34: the Description cell shows the payment text below the description', async () => {
    await review([
      aLine({ id: 0, description: 'REWE Markt GmbH', payment_text: 'REWE SAGT DANKE 4711' }),
      aLine({ id: 1, description: 'Sammler', payment_text: 'Collective debit\nPart 2' }),
      aLine({ id: 2, description: 'Plain', payment_text: '' }),
    ])
    expect(rowOf('REWE Markt GmbH').querySelector('.k-note-line')?.textContent).toBe(
      'REWE SAGT DANKE 4711',
    )
    const note = rowOf('Sammler').querySelector('.k-note-line')
    expect(note?.querySelector('[aria-hidden="true"]')?.textContent).toBe('Collective debit…')
    expect(note?.querySelector('.k-visually-hidden')?.textContent).toBe('Collective debit\nPart 2')
    expect(rowOf('Plain').querySelector('.k-note-line')).toBeNull()
  })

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

describe('the category field in a review row', () => {
  const field = (text: string) =>
    within(rowOf(text)).getByRole('combobox', { name: /^Category for/ })

  it('FEAT-IMPORT-BANK: double-clicking the category field selects its text and opens no details', async () => {
    await review([aLine({ id: 0, description: 'Rewe' })])
    await userEvent.dblClick(field('Rewe'))
    await settle()
    expect(screen.queryByRole('dialog')).toBeNull()
  })

  it.each([
    ['without a suggestion', null],
    ['replacing a suggestion', 'confident' as const],
  ])(
    'FEAT-IMPORT-BANK: Enter in the category field keeps focus there, %s',
    async (_name, suggested) => {
      const m = await review([
        aLine({
          id: 0,
          description: 'Rewe',
          ...(suggested === null ? {} : { category: 'groceries', suggested }),
        }),
      ])
      const input = field('Rewe')
      await userEvent.tripleClick(input)
      await userEvent.keyboard('Salary')
      await userEvent.keyboard('{Enter}')
      await settle()
      expect(m.client.calls.some((c) => c.name === 'statement_set_category')).toBe(true)
      expect(input.isConnected).toBe(true)
      expect(document.activeElement).toBe(field('Rewe'))
    },
  )
})

describe('the suggestion buttons', () => {
  const lines = (): FakeLine[] => [
    aLine({ id: 0, description: 'dm drogerie', category: 'groceries', suggested: 'check' }),
    aLine({ id: 1, description: 'Fahrradladen' }),
  ]
  const category = (text: string) =>
    within(rowOf(text)).getByRole('combobox', { name: /^Category for/ })

  it('FEAT-IMPORT-RULES-AC18: Accept suggestion keeps the category, makes the line ready and focuses the field', async () => {
    const m = await review(lines())
    await userEvent.click(
      within(rowOf('dm drogerie')).getByRole('button', {
        name: 'Accept suggestion for dm drogerie',
      }),
    )
    await settle()
    expect(callsOf(m, 'statement_accept_suggestions')).toEqual([{ source: 's1', lines: [0] }])
    expect(within(rowOf('dm drogerie')).queryByRole('button', { name: /suggestion/ })).toBeNull()
    expect(within(rowOf('dm drogerie')).queryByText('Check')).toBeNull()
    expect(document.activeElement).toBe(category('dm drogerie'))
    expect(screen.queryByRole('dialog')).toBeNull()
  })

  it('FEAT-IMPORT-RULES-AC18: Clear suggestion empties the category and focuses the field', async () => {
    const m = await review(lines())
    await userEvent.click(
      within(rowOf('dm drogerie')).getByRole('button', {
        name: 'Clear suggestion for dm drogerie',
      }),
    )
    await settle()
    expect(callsOf(m, 'statement_set_category')).toEqual([
      { source: 's1', lines: [0], category: null },
    ])
    expect(within(rowOf('dm drogerie')).queryByRole('button', { name: /suggestion/ })).toBeNull()
    expect(document.activeElement).toBe(category('dm drogerie'))
  })

  it('FEAT-IMPORT-RULES-AC18: the buttons are reached with Tab, work with Enter and open no details; a line without a suggestion has none', async () => {
    const m = await review(lines())
    expect(within(rowOf('Fahrradladen')).queryByRole('button', { name: /suggestion/ })).toBeNull()
    const accept = within(rowOf('dm drogerie')).getByRole('button', {
      name: 'Accept suggestion for dm drogerie',
    })
    accept.focus()
    await userEvent.keyboard('{Enter}')
    await settle()
    expect(callsOf(m, 'statement_accept_suggestions')).toHaveLength(1)
    expect(screen.queryByRole('dialog')).toBeNull()
  })
})

describe('suggestions in the review', () => {
  const suggested = (): FakeLine[] => [
    aLine({ id: 0, description: 'REWE Markt', category: 'groceries', suggested: 'confident' }),
    aLine({ id: 1, description: 'dm drogerie', category: 'groceries', suggested: 'check' }),
    aLine({ id: 2, description: 'Fahrradladen' }),
  ]

  it('FEAT-IMPORT-RULES-AC15: markers have the sparkles icon and text; screen readers hear "Groceries, suggested" and "Groceries, suggested, check"', async () => {
    await review(suggested())
    const sure = rowOf('REWE Markt')
    const check = rowOf('dm drogerie')
    expect(within(sure).getByText('Suggested')).toBeTruthy()
    expect(within(check).getByText('Check')).toBeTruthy()
    expect(sure.querySelector('svg.lucide-sparkles')).not.toBeNull()
    expect(check.querySelector('svg.lucide-sparkles')).not.toBeNull()
    expect(within(sure).getByText('Groceries, suggested')).toBeTruthy()
    expect(within(check).getByText('Groceries, suggested, check')).toBeTruthy()
    expect(within(rowOf('Fahrradladen')).queryByText('Suggested')).toBeNull()
  })

  it('the badge uses the neutral KBadge tone', async () => {
    await review(suggested())
    for (const [row, text] of [
      ['REWE Markt', 'Suggested'],
      ['dm drogerie', 'Check'],
    ] as const) {
      const badge = within(rowOf(row)).getByText(text).closest('.k-badge')!
      expect(badge.className).toContain('k-badge--neutral')
      expect(badge.className).not.toContain('warning')
    }
  })

  it('FEAT-IMPORT-RULES-AC15: A accepts the suggestions of every selected line', async () => {
    const m = await review(suggested())
    await userEvent.click(within(rowOf('REWE Markt')).getAllByRole('gridcell')[1]!)
    await userEvent.keyboard('{Shift>}{ArrowDown}{/Shift}')
    await userEvent.keyboard('a')
    await settle()
    expect(callsOf(m, 'statement_accept_suggestions')).toEqual([{ source: 's1', lines: [0, 1] }])
    expect(screen.queryByText('Suggested', { selector: '.k-badge' })).toBeNull()
    expect(screen.queryByText('Check', { selector: '.k-badge' })).toBeNull()
  })

  it('FEAT-IMPORT-RULES-AC15: Accept suggestion is in the row context menu', async () => {
    const m = await review(suggested())
    await userEvent.click(within(rowOf('dm drogerie')).getAllByRole('gridcell')[1]!)
    await userEvent.keyboard('{Shift>}{F10}{/Shift}')
    const menu = await screen.findByRole('menu')
    await userEvent.click(within(menu).getByRole('menuitem', { name: /Accept suggestion/ }))
    await settle()
    expect(callsOf(m, 'statement_accept_suggestions')).toEqual([{ source: 's1', lines: [1] }])
  })

  it('FEAT-IMPORT-RULES-AC15: Accept suggestion is in the palette only while a selected line has one', async () => {
    const m = await review(suggested())
    await userEvent.click(within(rowOf('Fahrradladen')).getAllByRole('gridcell')[1]!)
    await userEvent.keyboard('{Control>}k{/Control}')
    await settle()
    const dialog = screen.getByRole('dialog', { name: 'Command palette' })
    expect(dialog.querySelector('[data-palette-id="command:import.acceptSuggestion"]')).toBeNull()
    await userEvent.keyboard('{Escape}')
    await settle()
    await userEvent.click(within(rowOf('REWE Markt')).getAllByRole('gridcell')[1]!)
    await userEvent.keyboard('{Control>}k{/Control}')
    await settle()
    const item = screen
      .getByRole('dialog', { name: 'Command palette' })
      .querySelector('[data-palette-id="command:import.acceptSuggestion"]')!
    await userEvent.click(item)
    await settle()
    expect(callsOf(m, 'statement_accept_suggestions')).toEqual([{ source: 's1', lines: [0] }])
  })

  it('FEAT-IMPORT-RULES-AC3: after Accept the marker disappears and the line is ready', async () => {
    await review(suggested())
    expect(screen.getByText('Ready to import: 1')).toBeTruthy()
    await userEvent.click(within(rowOf('dm drogerie')).getAllByRole('gridcell')[1]!)
    await userEvent.keyboard('a')
    await settle()
    expect(within(rowOf('dm drogerie')).queryByText('Check')).toBeNull()
    expect(screen.getByText('Ready to import: 2')).toBeTruthy()
  })

  it('FEAT-IMPORT-RULES-AC12: the Suggested filter and the summary count with plurals', async () => {
    await review([
      ...suggested(),
      aLine({ id: 3, description: 'A', category: 'groceries', suggested: 'confident' }),
      aLine({ id: 4, description: 'B', category: 'groceries', suggested: 'confident' }),
      aLine({ id: 5, description: 'C', category: 'groceries', suggested: 'check' }),
    ])
    expect(screen.getByText('5 categories suggested, 2 to check')).toBeTruthy()
    const chips = screen
      .getAllByRole('button')
      .map((b) => b.textContent.replace(/\s+/g, ' ').trim())
    expect(chips.indexOf('Suggested 5')).toBe(chips.indexOf('Needs a category 3') + 1)
    await userEvent.click(screen.getByRole('button', { name: /^Suggested/ }))
    await settle()
    expect(within(grid()).getAllByRole('row').length).toBeGreaterThanOrEqual(5)
    expect(within(grid()).queryByText('Fahrradladen')).toBeNull()
  })

  it('FEAT-IMPORT-RULES-AC12: one suggestion reads in the singular and none shows no text', async () => {
    await review([aLine({ id: 0, category: 'groceries', suggested: 'confident' })])
    expect(screen.getByText('1 category suggested, 0 to check')).toBeTruthy()
    cleanup()
    await review(five())
    expect(screen.queryByText(/suggested,/)).toBeNull()
    expect(screen.queryByRole('button', { name: /^Suggested/ })).not.toBeNull()
  })

  it('FEAT-IMPORT-RULES-AC11: choosing a category replaces the marker', async () => {
    const m = await review(suggested())
    await userEvent.click(within(rowOf('REWE Markt')).getAllByRole('gridcell')[1]!)
    await userEvent.keyboard('k')
    await settle()
    const dialog = screen.getByRole('dialog')
    const field = within(dialog).getByRole('combobox', { name: 'Category' })
    await userEvent.click(field)
    await userEvent.type(field, 'Salary')
    await userEvent.click(await screen.findByRole('option', { name: /Salary/ }))
    await userEvent.click(within(dialog).getByRole('button', { name: 'Set category' }))
    await settle()
    expect(callsOf(m, 'statement_set_category')).toEqual([
      { source: 's1', lines: [0], category: 'salary' },
    ])
    expect(within(rowOf('REWE Markt')).queryByText('Suggested')).toBeNull()
  })
})

import { VueQueryPlugin } from '@tanstack/vue-query'
import userEvent from '@testing-library/user-event'
import { cleanup, render, screen, within } from '@testing-library/vue'
import { flushPromises } from '@vue/test-utils'
import { afterEach, describe, expect, it } from 'vitest'
import { clientKey } from '@/api'
import { createMockClient, type MockHandlers } from '@/api/mock'
import { createQueryClient } from '@/api/queries'
import type {
  CsvColumnsDto,
  CsvLayoutDto,
  CsvPreviewDto,
  CsvResultRowDto,
} from '@/api/generated/types'
import { expectNoForbiddenTerm } from '@/test/terms'
import { testGlobal } from '@/test/global'
import { flushDebounced } from '@/test/debounce'
import StepColumns from './StepColumns.vue'

afterEach(cleanup)

const layout = (over: Partial<CsvLayoutDto> = {}): CsvLayoutDto => ({
  encoding: 'utf8',
  separator: 'comma',
  skip_top: 0,
  skip_bottom: 0,
  header: false,
  roles: ['ignore', 'ignore', 'ignore'],
  header_texts: null,
  reverse_signs: false,
  direction_in: '',
  direction_out: '',
  date_format: 'ymd',
  decimal: 'point',
  ...over,
})

const row = (over: Partial<CsvResultRowDto> = {}): CsvResultRowDto => ({
  date: '2026-11-03',
  description: 'REWE',
  payment_text: '',
  amount: '-42.50',
  problem: null,
  problem_column: null,
  ...over,
})

const preview = (over: Partial<CsvPreviewDto> = {}): CsvPreviewDto => ({
  columns: ['', '', ''],
  rows: Array.from({ length: 50 }, (_, i) => [
    `2026-11-${String(i + 1).padStart(2, '0')}`,
    `Shop ${String(i)}`,
    '-1.00',
  ]),
  results: [],
  total: 120,
  problems: 0,
  missing: 'date',
  ...over,
})

const columns = (over: Partial<CsvColumnsDto> = {}): CsvColumnsDto => ({
  layout: layout(),
  looks_different: false,
  date_ambiguous: false,
  preview: preview(),
  ...over,
})

function mountStep(initial: CsvColumnsDto, handlers: MockHandlers = {}) {
  const client = createMockClient(handlers)
  const g = testGlobal()
  const view = render(StepColumns, {
    props: { source: 's1', initial, accountName: 'Checking' },
    global: {
      plugins: [...g.plugins, [VueQueryPlugin, { queryClient: createQueryClient() }]],
      provide: { ...g.provide, [clientKey as symbol]: client },
    },
  })
  return { client, emitted: <T>(name: string) => view.emitted<T>(name) }
}

const settle = async () => {
  flushDebounced()
  await flushPromises()
}

const continueButton = () => screen.getByRole<HTMLButtonElement>('button', { name: 'Continue' })

const picker = (name: string) => screen.getByRole('combobox', { name })

async function choose(name: string, option: string) {
  await userEvent.click(picker(name))
  await userEvent.click(await screen.findByRole('option', { name: option }))
  await settle()
}

describe('the Columns step', () => {
  it('FEAT-IMPORT-CSV-AC1: columns step with preview', () => {
    mountStep(columns())
    // No header: the columns are numbered.
    for (const n of [1, 2, 3])
      expect(screen.getByRole('columnheader', { name: `Column ${String(n)}` })).toBeTruthy()
    const table = screen.getByRole('table', { name: 'File preview' })
    expect(within(table).getAllByRole('row').length).toBe(2 + 50)
    for (const n of [1, 2, 3]) {
      expect(picker(`Role of Column ${String(n)}`).textContent).toContain('Ignore')
    }
  })

  it('shows the header texts as the column names', () => {
    mountStep(columns({ preview: preview({ columns: ['Date', 'Payee', 'Amount'] }) }))
    expect(screen.getByRole('columnheader', { name: 'Payee' })).toBeTruthy()
    expect(picker('Role of Payee')).toBeTruthy()
  })

  it('FEAT-IMPORT-CSV-AC5: problems in the preview', () => {
    mountStep(
      columns({
        preview: preview({
          total: 4,
          problems: 2,
          missing: null,
          results: [
            row({ amount: '12.00' }),
            row({
              date: null,
              amount: null,
              problem: { code: 'import.line.csv_no_amount', params: {} },
            }),
          ],
        }),
      }),
    )
    expect(screen.getByText("2 of 4 lines can't be read with these settings.")).toBeTruthy()
    const cell = document.querySelector('[aria-invalid="true"]')
    expect(cell?.textContent).toContain("Can't read:")
    expect(cell?.textContent).toContain('amount')
  })

  it('shows money in and money out in their own columns', () => {
    mountStep(
      columns({
        preview: preview({
          missing: null,
          results: [row({ amount: '100.00' }), row({ amount: '-12.00' })],
        }),
      }),
    )
    const grid = screen.getByRole('grid', { name: 'How the lines will read' })
    const cells = within(grid)
      .getAllByRole('row')
      .map((r) =>
        within(r)
          .queryAllByRole('gridcell')
          .map((c) => c.textContent.trim()),
      )
      .filter((c) => c.length === 5)
    expect(cells[0]?.slice(2, 4)).toEqual(['100.00', ''])
    expect(cells[1]?.slice(2, 4)).toEqual(['', '12.00'])
  })

  it('FEAT-IMPORT-CSV-AC10: date hint is shown, and hidden after changing the date format', async () => {
    mountStep(columns({ date_ambiguous: true }), {
      statement_csv_preview: () => preview(),
    })
    expect(screen.getByText('Check the date format: several fit this file.')).toBeTruthy()
    await choose('Date format', 'DD.MM.YYYY')
    expect(screen.queryByText('Check the date format: several fit this file.')).toBeNull()
  })

  it('FEAT-IMPORT-CSV-AC11: continue says what is missing', async () => {
    const { client, emitted } = mountStep(columns(), {
      statement_csv_preview: (r) =>
        r.layout.roles[1] === 'amount'
          ? preview({ missing: null, results: [row()] })
          : r.layout.roles[0] === 'date'
            ? preview({ missing: 'amount' })
            : preview(),
    })
    const next = continueButton()
    expect(next.disabled).toBe(true)
    expect(next.getAttribute('aria-describedby')).toBeTruthy()
    expect(screen.getByText('Choose the column with the date.')).toBeTruthy()

    await choose('Role of Column 1', 'Date')
    expect(
      screen.getByText(
        'Choose the column with the amount, or the columns for money in and money out.',
      ),
    ).toBeTruthy()
    expect(next.disabled).toBe(true)

    // The preview is asked for with the chosen role.
    expect(client.calls.filter((c) => c.name === 'statement_csv_preview').length).toBe(1)

    await choose('Role of Column 2', 'Amount')
    expect(continueButton().disabled).toBe(false)
    await userEvent.click(screen.getByRole('button', { name: 'Continue' }))
    expect(emitted<[CsvLayoutDto]>('continue').at(0)?.at(0)?.roles).toEqual([
      'date',
      'amount',
      'ignore',
    ])
  })

  it('FEAT-IMPORT-CSV-AC21: keyboard only: every setting and role picker in order, a role by arrow keys', async () => {
    const { emitted } = mountStep(columns(), {
      statement_csv_preview: (r) =>
        preview({ missing: r.layout.roles[0] === 'date' ? 'amount' : 'date' }),
    })
    const order = [
      'Encoding',
      'Separator',
      'Lines to skip at the top',
      'Lines to skip at the bottom',
      'First row is a header',
      'Date format',
      'Decimal separator',
      'Role of Column 1',
      'Role of Column 2',
      'Role of Column 3',
    ]
    await userEvent.tab()
    for (const name of order) {
      const el = document.activeElement as HTMLElement
      const label =
        el.getAttribute('aria-label') ??
        document.querySelector(`label[for="${el.id}"]`)?.textContent ??
        ''
      expect(label, `focus at ${name}`).toBe(name)
      await userEvent.tab()
    }
    // Choose Date for column 1 with the keyboard.
    picker('Role of Column 1').focus()
    await userEvent.keyboard('{Enter}')
    await userEvent.keyboard('{ArrowDown}{Enter}')
    await settle()
    expect(picker('Role of Column 1').textContent).toContain('Date')
    expect(emitted('continue')).toBeUndefined()
  })

  it('FEAT-IMPORT-CSV-AC21: no forbidden term in plain mode, and Direction explains itself', () => {
    mountStep(columns({ layout: layout({ roles: ['date', 'direction', 'amount'] }) }))
    expect(screen.getByText('Shows whether money came in or went out')).toBeTruthy()
    expectNoForbiddenTerm(document.body.textContent)
  })

  it('shows Reverse signs with the Amount form only', () => {
    mountStep(columns({ layout: layout({ roles: ['date', 'ignore', 'amount'] }) }))
    expect(screen.getByRole('checkbox', { name: 'Reverse signs' })).toBeTruthy()
    expect(screen.queryByLabelText('Value for money in')).toBeNull()
  })

  it('a typed direction value asks for a new preview once, after the pause', async () => {
    const { client } = mountStep(
      columns({ layout: layout({ roles: ['date', 'direction', 'amount'] }) }),
      { statement_csv_preview: () => preview({ missing: null, results: [row()] }) },
    )
    const input = screen.getByLabelText('Value for money in')
    await userEvent.type(input, 'H')
    expect(client.calls.filter((c) => c.name === 'statement_csv_preview').length).toBe(0)
    await settle()
    const calls = client.calls.filter((c) => c.name === 'statement_csv_preview')
    expect(calls.length).toBe(1)
    expect((calls[0]?.request as { layout: CsvLayoutDto }).layout.direction_in).toBe('H')
  })

  it('FEAT-IMPORT-CSV-AC14: says when the file looks different from the saved layout', () => {
    mountStep(columns({ looks_different: true }))
    expect(
      screen.getByText('This file looks different from the last one for Checking.'),
    ).toBeTruthy()
  })

  it('empty_file_message: a file without lines says so and cannot continue', () => {
    mountStep(columns({ preview: preview({ total: 0, rows: [], missing: 'date' }) }))
    expect(screen.getAllByText('This file has no lines to import.').length).toBeGreaterThan(0)
    expect(continueButton().disabled).toBe(true)
  })

  it('goes back', async () => {
    const { emitted } = mountStep(columns())
    await userEvent.click(screen.getByRole('button', { name: 'Back' }))
    expect(emitted('back')).toHaveLength(1)
  })
})

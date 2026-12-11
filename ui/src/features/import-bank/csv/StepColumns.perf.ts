/**
 * @vitest-environment jsdom
 *
 * Scale check of the Columns step, run by `just perf`, not by `just check` (NFR-PERFORMANCE
 * 4.1; FEAT-IMPORT-CSV-AC20): changing a role of a 50-row preview shows the new preview
 * without a noticeable delay. The budget is twice the 100 ms of the core's preview.
 */
import { VueQueryPlugin } from '@tanstack/vue-query'
import userEvent from '@testing-library/user-event'
import { cleanup, render, screen, within } from '@testing-library/vue'
import { flushPromises } from '@vue/test-utils'
import { afterEach, describe, expect, it } from 'vitest'
import { clientKey } from '@/api'
import { createMockClient } from '@/api/mock'
import { createQueryClient } from '@/api/queries'
import type { CsvColumnsDto, CsvPreviewDto } from '@/api/generated/types'
import { testGlobal } from '@/test/global'
import StepColumns from './StepColumns.vue'

afterEach(cleanup)

const BUDGET_MS = 200

const preview = (missing: CsvPreviewDto['missing']): CsvPreviewDto => ({
  columns: ['Date', 'Payee', 'Amount'],
  rows: Array.from({ length: 50 }, (_, i) => [
    `2026-11-${String(i + 1)}`,
    `Shop ${String(i)}`,
    '-1.00',
  ]),
  results: Array.from({ length: 50 }, (_, i) => ({
    date: '2026-11-03',
    description: `Shop ${String(i)}`,
    payment_text: '',
    amount: '-1.00',
    problem: null,
    problem_column: null,
  })),
  total: 10_000,
  problems: 0,
  missing,
})

describe('the Columns step at scale', () => {
  it('FEAT-IMPORT-CSV-AC20: a role change shows the new preview within the budget', async () => {
    const initial: CsvColumnsDto = {
      layout: {
        encoding: 'utf8',
        separator: 'comma',
        skip_top: 0,
        skip_bottom: 0,
        header: true,
        roles: ['ignore', 'ignore', 'ignore'],
        header_texts: ['Date', 'Payee', 'Amount'],
        reverse_signs: false,
        direction_in: '',
        direction_out: '',
        date_format: 'ymd',
        decimal: 'point',
      },
      looks_different: false,
      date_ambiguous: false,
      preview: preview('date'),
    }
    const g = testGlobal()
    render(StepColumns, {
      props: { source: 's1', initial, accountName: 'Checking' },
      global: {
        plugins: [...g.plugins, [VueQueryPlugin, { queryClient: createQueryClient() }]],
        provide: {
          ...g.provide,
          [clientKey as symbol]: createMockClient({
            statement_csv_preview: () => preview('amount'),
          }),
        },
      },
    })
    const table = screen.getByRole('table', { name: 'File preview' })
    expect(within(table).getAllByRole('row').length).toBe(52)
    await userEvent.click(screen.getByRole('combobox', { name: 'Role of Date' }))
    const option = await screen.findByRole('option', { name: 'Date' })
    const started = performance.now()
    await userEvent.click(option)
    await flushPromises()
    const took = performance.now() - started
    console.log(`role change with a 50-row preview: ${String(Math.round(took))} ms`)
    expect(
      screen.getByText(
        'Choose the column with the amount, or the columns for money in and money out.',
      ),
    ).toBeTruthy()
    expect(took).toBeLessThanOrEqual(BUDGET_MS)
  })
})

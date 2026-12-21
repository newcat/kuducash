import { cleanup, screen, waitFor, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import type {
  CommodityDto,
  EntryFormDto,
  RegisterEntryDto,
  RegisterLineDto,
  SplitDto,
} from '@/api/generated/types'
import { resetToasts } from '@/design-system/components/toast'
import { PREFS_KEY, usePrefsStore } from '@/stores/prefs'
import { ACCOUNTS, mountShell, openBookHandlers, settle, stubLayout } from '@/test/shell'

/** Expanding a transaction, and the entry and edit rows in the columns (FEAT-REGISTER 2.7, 5.10, 10.2). */

const EUR = 'c-eur'
const COMMODITIES: CommodityDto[] = [
  {
    id: EUR,
    namespace: 'CURRENCY',
    symbol: 'EUR',
    name: 'Euro',
    scale: 2,
    is_currency: true,
    isin: null,
    price_provider: null,
    provider_params: [],
  },
]

function split(id: string, account: string, value: string, memo = ''): SplitDto {
  return {
    id,
    account,
    value,
    amount: value,
    memo,
    action: null,
    reconcile: { kind: 'not_reconciled' },
    bank_ref: null,
  }
}

/** A −210.00 purchase split three ways (AC39), and a simple −42.50 one. */
const IKEA = [
  split('s1', 'checking', '-210.00'),
  split('s2', 'groceries', '150.00', 'shelves'),
  split('s3', 'card', '35.00', 'candles'),
  split('s4', 'cash', '25.00'),
]
const REWE = [split('r1', 'checking', '-42.50'), split('r2', 'groceries', '42.50')]
/** A simple −42.50 purchase whose splits have memos (AC43). */
const ALDI = [
  split('a1', 'checking', '-42.50', 'card 4711'),
  split('a2', 'groceries', '42.50', 'milk'),
]

/**
 * The lines the core sends (its tests prove the rules and signs): rows with several
 * splits or any memo expand; plain is Checking's memo line (no value), then the other
 * side, negated.
 */
function linesOf(splits: SplitDto[], sign: 'plain' | 'expert'): RegisterLineDto[] {
  const memos = splits.some((s) => s.memo !== '')
  if (sign === 'expert')
    return splits.length > 2 || memos ? splits.map((s) => ({ split: s.id, value: s.value })) : []
  const own = splits.filter((s) => s.account === 'checking')
  const others = splits.filter((s) => s.account !== 'checking')
  if (others.length < 2 && !memos) return []
  return [
    ...own.filter((s) => s.memo !== '').map((s) => ({ split: s.id, value: null })),
    ...others.map((s) => ({
      split: s.id,
      value: s.value.startsWith('-') ? s.value.slice(1) : `-${s.value}`,
    })),
  ]
}

function entry(
  id: string,
  description: string,
  splits: SplitDto[],
  sign: 'plain' | 'expert',
): RegisterEntryDto {
  const amount = (splits[0] as SplitDto).value
  return {
    transaction: {
      id,
      currency: EUR,
      post_date: '2026-11-25',
      entered_at: '2026-11-25T10:00:00Z',
      number: null,
      description,
      notes: null,
      splits,
      void: null,
    },
    amounts: [{ amount, commodity: EUR }],
    balance: amount,
    status: 'not_reconciled',
    voided_amounts: [],
    security: null,
    lines: linesOf(splits, sign),
  }
}

function formOf(id: string): EntryFormDto {
  const splits = id === 'ikea' ? IKEA : REWE
  return {
    transaction: id,
    account: 'checking',
    currency: EUR,
    sign: 'plain',
    post_date: '2026-11-25',
    number: null,
    description: id === 'ikea' ? 'IKEA' : 'REWE Markt',
    total: { value: (splits[0] as SplitDto).value, amount: null },
    memo: '',
    notes: '',
    lines: splits.slice(1).map((s) => ({
      split: s.id,
      account: s.account,
      memo: s.memo,
      portion: { value: s.value.startsWith('-') ? s.value.slice(1) : `-${s.value}`, amount: null },
    })),
  }
}

function handlers(empty = false, withMemos = false) {
  return openBookHandlers({
    list_accounts: (r) => ({ total: ACCOUNTS.length, offset: r.offset, rows: ACCOUNTS }),
    list_commodities: () => ({ total: 1, offset: 0, rows: COMMODITIES }),
    register_page: (r) => {
      const rows = empty
        ? []
        : [
            entry('ikea', 'IKEA', IKEA, r.query.sign),
            entry('rewe', 'REWE Markt', REWE, r.query.sign),
            ...(withMemos ? [entry('aldi', 'ALDI', ALDI, r.query.sign)] : []),
          ]
      return { total: rows.length, matched: rows.length, offset: r.offset, rows }
    },
    register_position_of: (r) =>
      r.transaction === 'ikea' ? 0 : r.transaction === 'rewe' ? 1 : null,
    entry_form: (r) => ({ form: formOf(r.transaction), reconciled: false }),
    suggest_conversion: () => null,
  })
}

async function open(empty = false, withMemos = false) {
  await mountShell({ path: '/accounts/checking', handlers: handlers(empty, withMemos) })
  await settle()
}

const row = (text: string) =>
  screen.getAllByRole('row').find((r) => r.textContent.includes(text)) as HTMLElement
const cell = (text: string, column: string) =>
  row(text).querySelector<HTMLElement>(`[role="gridcell"][data-column="${column}"]`) as HTMLElement
/** What a line shows, without its screen-reader text. */
function shown(el: HTMLElement): string {
  const copy = el.cloneNode(true) as HTMLElement
  for (const hidden of copy.querySelectorAll('.k-visually-hidden')) hidden.remove()
  return copy.textContent.replace(/[  ]/g, ' ').trim()
}
const lineCells = (text: string, column: string) =>
  [...row(text).querySelectorAll<HTMLElement>(`.k-table__line[data-column="${column}"]`)].map(shown)
const editRow = () => screen.getByRole('group', { name: 'Edit transaction' })
const queryEditRow = () => screen.queryByRole('group', { name: 'Edit transaction' })
const headers = () => screen.getAllByRole('columnheader').map((h) => h.textContent.trim())
/** The grid column a header names, 1-based, as the edit row's fields use it. */
const columnIndex = (header: string) => headers().findIndex((h) => h.startsWith(header)) + 1
const columnOf = (header: string) => String(columnIndex(header))
/** The grid cell an element of the edit row sits in. */
const placed = (el: Element) => (el.closest('[style*="grid-column"]') as HTMLElement).style

let restore: () => void
beforeEach(() => {
  localStorage.clear()
  resetToasts()
  restore = stubLayout()
})
afterEach(() => {
  restore()
  cleanup()
})

describe('expanding a transaction (FEAT-REGISTER 2.7)', () => {
  it('FEAT-REGISTER-AC39: the disclosure shows the other side in the columns, in this account’s direction', async () => {
    await open()
    expect(lineCells('IKEA', 'category')).toEqual([])
    const show = within(row('IKEA')).getByRole('button', { name: 'Show categories' })
    expect(show.getAttribute('aria-expanded')).toBe('false')
    await userEvent.click(show)
    await settle()
    expect(lineCells('IKEA', 'category')).toEqual(['Groceries', 'Credit card', 'Cash'])
    expect(lineCells('IKEA', 'description')).toEqual(['shelves', 'candles', ''])
    expect(lineCells('IKEA', 'amount')).toEqual(['−150.00', '−35.00', '−25.00'])
    expect(lineCells('IKEA', 'balance')).toEqual(['', '', ''])
    const hide = within(row('IKEA')).getByRole('button', { name: 'Hide categories' })
    expect(hide.getAttribute('aria-expanded')).toBe('true')
    // The lines are part of the Category cell's accessible text.
    expect(cell('IKEA', 'category').textContent).toContain(
      'Groceries, minus 150 euros: shelves; Credit card, minus 35 euros: candles; Cash, minus 25 euros',
    )
    // A transaction with one other split and no memos has nothing to expand.
    expect(within(row('REWE')).queryByRole('button', { name: /categories/ })).toBeNull()
  })

  it('FEAT-REGISTER-AC43: a two-split row with memos expands; its first line is the memo with Checking and no amount', async () => {
    await open(false, true)
    await userEvent.click(within(row('ALDI')).getByRole('button', { name: 'Show categories' }))
    await settle()
    expect(lineCells('ALDI', 'description')).toEqual(['card 4711', 'milk'])
    expect(lineCells('ALDI', 'category')).toEqual(['Checking', 'Groceries'])
    expect(lineCells('ALDI', 'amount')).toEqual(['', '−42.50'])
    // The lines, memos included, are the Category cell's accessible text.
    expect(cell('ALDI', 'category').textContent).toContain(
      'Checking: card 4711; Groceries, minus 42 euros 50: milk',
    )
  })

  it('FEAT-REGISTER-AC39: Space on the selected row expands and collapses it', async () => {
    await open()
    await userEvent.click(cell('IKEA', 'date'))
    await settle()
    await userEvent.keyboard(' ')
    await settle()
    expect(lineCells('IKEA', 'amount')).toHaveLength(3)
    await userEvent.keyboard(' ')
    await settle()
    expect(lineCells('IKEA', 'amount')).toHaveLength(0)
  })

  it('FEAT-REGISTER-AC32: expert mode shows every split expanded, until Show all splits is off', async () => {
    localStorage.setItem(PREFS_KEY, JSON.stringify({ expert: true }))
    await open()
    await waitFor(() => {
      expect(lineCells('IKEA', 'category')).toHaveLength(4)
    })
    expect(lineCells('IKEA', 'category')[0]).toBe('Checking')
    expect(lineCells('IKEA', 'credit')).toEqual(['210.00', '', '', ''])
    expect(lineCells('IKEA', 'debit')).toEqual(['', '150.00', '35.00', '25.00'])
    expect(lineCells('IKEA', 'status')).toEqual(['n', 'n', 'n', 'n'])
    usePrefsStore().set('showAllSplits', false)
    await settle()
    expect(lineCells('IKEA', 'category')).toHaveLength(0)
    expect(within(row('IKEA')).getByRole('button', { name: 'Show splits' })).toBeTruthy()
  })
})

describe('the edit row in the columns (FEAT-REGISTER 5.10, 10.2)', () => {
  it('FEAT-REGISTER-AC33: fields sit in their columns, named after them, with no visible label', async () => {
    await open()
    await userEvent.dblClick(cell('REWE', 'description'))
    await settle()
    const fields: [string, Element][] = [
      ['Date', within(editRow()).getByLabelText('Date')],
      ['Description', within(editRow()).getByRole('combobox', { name: 'Description' })],
      ['Category', within(editRow()).getByRole('combobox', { name: 'Category' })],
      ['Amount', within(editRow()).getByLabelText('Amount')],
    ]
    for (const [header, field] of fields) {
      expect(placed(field).gridColumn, header).toBe(columnOf(header))
      expect(placed(field).gridRow, header).toBe('1')
    }
    for (const label of editRow().querySelectorAll('.k-field__label')) {
      if (label.textContent.trim() !== 'Note')
        expect(label.classList).toContain('k-visually-hidden')
    }
  })

  it('FEAT-REGISTER-AC34: a double click focuses the field of the clicked column, its text selected', async () => {
    await open()
    await userEvent.dblClick(cell('REWE', 'amount'))
    await settle()
    const amount = within(editRow()).getByLabelText<HTMLInputElement>('Amount')
    await waitFor(() => {
      expect(document.activeElement).toBe(amount)
    })
    expect(amount.selectionEnd! - amount.selectionStart!).toBe(amount.value.length)
    await userEvent.keyboard('{Escape}')
    await settle()
    await userEvent.dblClick(cell('REWE', 'date'))
    await settle()
    await waitFor(() => {
      expect(editRow().querySelector('[data-field="date"]')?.contains(document.activeElement)).toBe(
        true,
      )
    })
  })

  it('FEAT-REGISTER-AC34: a double click on an expanded line focuses that line in the split editor', async () => {
    await open()
    await userEvent.click(within(row('IKEA')).getByRole('button', { name: 'Show categories' }))
    await settle()
    const second = row('IKEA').querySelector('.k-table__line[data-line="1"][data-column="amount"]')
    await userEvent.dblClick(second as HTMLElement)
    await settle()
    const line = within(editRow()).getByRole('group', { name: 'Line 2' })
    await waitFor(() => {
      expect(document.activeElement).toBe(within(line).getByLabelText('Amount'))
    })
  })

  it('FEAT-REGISTER-AC40: note, Split and direction are on the second line; Discard and Save end the footer', async () => {
    await open()
    await userEvent.dblClick(cell('REWE', 'description'))
    await settle()
    const note = within(editRow()).getByRole('button', { name: 'Add note' })
    expect(placed(note).gridColumn).toBe(columnOf('Description'))
    expect(placed(note).gridRow).toBe('2')
    await userEvent.click(note)
    await settle()
    const field = within(editRow()).getByLabelText('Note')
    expect(field.tagName).toBe('TEXTAREA')
    expect(field.closest('[data-field="notes"]')).not.toBeNull()
    expect(document.activeElement).toBe(field)
    expect(placed(field).gridColumn).toBe(columnOf('Description'))
    expect(placed(field).gridRow).toBe('2')
    const split = within(editRow()).getByRole('button', { name: 'Split' })
    expect(placed(split).gridColumn).toBe(columnOf('Category'))
    expect(placed(split).gridRow).toBe('2')
    const direction = within(editRow()).getByRole('radiogroup', { name: 'Direction' })
    expect(direction.style.gridRow).toBe('2')
    expect(direction.style.gridColumn.endsWith(` / ${String(columnIndex('Amount') + 1)}`)).toBe(
      true,
    )
    const actions = editRow().querySelector('.entry-row__actions') as HTMLElement
    expect(
      within(actions)
        .getAllByRole('button')
        .map((b) => b.textContent.trim()),
    ).toEqual(['Discard', 'Save'])
    await userEvent.click(within(actions).getByRole('button', { name: 'Discard' }))
    await settle()
    expect(queryEditRow()).toBeNull()
  })

  it('FEAT-REGISTER-AC36: split lines sit in the columns; the direction button flips a line', async () => {
    await open()
    await userEvent.dblClick(cell('IKEA', 'description'))
    await settle()
    const third = within(editRow()).getByRole('group', { name: 'Line 3' })
    expect(placed(within(third).getByLabelText('Memo')).gridColumn).toBe(columnOf('Description'))
    expect(placed(within(third).getByRole('combobox', { name: 'Category' })).gridColumn).toBe(
      columnOf('Category'),
    )
    const amount = within(third).getByLabelText<HTMLInputElement>('Amount')
    expect(placed(amount).gridColumn).toBe(columnOf('Amount'))
    expect(amount.value).toBe('−25.00')
    await userEvent.click(within(third).getByRole('button', { name: 'Switch to Money in' }))
    await settle()
    expect(amount.value).toBe('+25.00')
    expect(within(editRow()).getByRole('status').textContent).toContain('€50.00 left to assign')
  })

  it('FEAT-REGISTER-AC37: an empty register shows the entry row with visible labels', async () => {
    await open(true)
    const entryRow = screen.getByRole('group', { name: 'New transaction' })
    expect(entryRow.classList).toContain('entry-row--stacked')
    for (const label of entryRow.querySelectorAll('.k-field__label'))
      expect(label.classList).not.toContain('k-visually-hidden')
    expect(within(entryRow).getByRole('combobox', { name: 'Description' })).toBeTruthy()
  })
})

/* eslint-disable vue/one-component-per-file -- each editor gets a small host holding its state, as EntryRow does */
import { cleanup, render, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { flushPromises } from '@vue/test-utils'
import { afterEach, describe, expect, it } from 'vitest'
import { defineComponent, h, ref } from 'vue'
import { clientKey } from '@/api'
import type { AccountDto, CommodityDto } from '@/api/generated/types'
import { createMockClient } from '@/api/mock'
import { testGlobal } from '@/test/global'
import { ACCOUNTS } from '@/test/shell'
import {
  newForm,
  openSplit,
  toExpert,
  withSpare,
  type EntryFormState,
  type ExpertState,
} from './entry-form'
import ExpertSplitEditor from './ExpertSplitEditor.vue'
import SplitEditor from './SplitEditor.vue'
import { entryGrid } from './entry-layout'
import { flushDebounced } from '@/test/debounce'

const GRID = entryGrid(['date', 'description', 'category', 'status', 'amount', 'balance'])

const EUR: CommodityDto = {
  id: 'c-eur',
  namespace: 'CURRENCY',
  symbol: 'EUR',
  name: 'Euro',
  scale: 2,
  is_currency: true,
  isin: null,
  price_provider: null,
  provider_params: [],
}
const USD: CommodityDto = {
  id: 'c-usd',
  namespace: 'CURRENCY',
  symbol: 'USD',
  name: 'US Dollar',
  scale: 2,
  is_currency: true,
  isin: null,
  price_provider: null,
  provider_params: [],
}
const savings = ACCOUNTS.find((a) => a.id === 'savings') as AccountDto
const checking = ACCOUNTS.find((a) => a.id === 'checking') as AccountDto
const BOOK: AccountDto[] = [
  ...ACCOUNTS,
  { ...savings, id: 'household', name: 'Household', class: 'expense', kind: 'category' },
  { ...savings, id: 'savings-us', name: 'Savings US', commodity: USD.id },
]
const commodityOf = (a: string) => (BOOK.find((x) => x.id === a)?.commodity === USD.id ? USD : EUR)
const needsConverted = (a: string) => commodityOf(a).id !== EUR.id

function receipt(lines: [string, string, ('plus' | 'minus')?][]): EntryFormState {
  const f = newForm({ account: 'checking', date: '2026-03-01', defaultDirection: 'minus' })
  f.total = { magnitude: '100.00', direction: 'minus' }
  const opened = openSplit({ ...f, lines: [{ ...f.lines[0]!, account: lines[0]?.[0] ?? null }] })
  const first = opened.lines[0]!
  return withSpare({
    ...opened,
    lines: lines.map(([account, magnitude, direction], i) => ({
      ...(i === 0 ? first : { ...first, key: `k${String(i)}`, split: null }),
      account,
      portion: { magnitude, direction: direction ?? 'minus' },
    })),
  })
}

/** Mounts the editor with its form held in a ref, as EntryRow does. */
function mountPlain(initial: EntryFormState, extra: Record<string, unknown> = {}, format = {}) {
  const form = ref(initial)
  const client = createMockClient({
    suggest_conversion: () => ({
      rate: '0.92',
      rate_date: '2026-11-20',
      value: '70.00',
      amount: '76.09',
    }),
  })
  const Host = defineComponent({
    setup: () => () =>
      h(SplitEditor, {
        form: form.value,
        register: checking,
        accounts: BOOK,
        expert: false,
        language: 'en',
        errors: {},
        commodityOf,
        currency: EUR,
        needsConverted,
        unassigned: false,
        layout: 'stacked',
        grid: GRID,
        ...extra,
        onEdit: (apply: (f: EntryFormState) => EntryFormState) => {
          form.value = apply(form.value)
        },
      }),
  })
  const g = testGlobal({ format })
  render(Host, { global: { ...g, provide: { ...g.provide, [clientKey as symbol]: client } } })
  return { form }
}

afterEach(() => {
  cleanup()
})

/** Text with no-break spaces as plain ones. */
const text = (el: Element) => el.textContent.replace(/[\u00a0\u202f]/g, ' ')

/** The value of a field found by its label or role. */
const val = (el: Element) => (el as HTMLInputElement).value

const line = (n: number) => screen.getByRole('group', { name: `Line ${String(n)}` })

describe('SplitEditor', () => {
  it('FEAT-REGISTER-AC8: 100,00 with 70,00 and 18,00 shows "⚠ 12,00 € left to assign" with the warning icon', () => {
    mountPlain(
      receipt([
        ['groceries', '70.00'],
        ['household', '18.00'],
      ]),
      {},
      { formats: 'de-DE' },
    )
    const footer = screen.getByRole('status')
    expect(text(footer)).toContain('12,00 € left to assign')
    expect(footer.querySelector('[data-icon="triangle-alert"]')).not.toBeNull()
    expect(footer.classList.contains('split-editor__footer--warning')).toBe(true)
  })

  it('FEAT-REGISTER-AC44: below the total, a Checking line has a memo field in the Description column', async () => {
    const { form } = mountPlain(receipt([['groceries', '100.00']]), { layout: 'columns' })
    const own = screen.getByRole('group', { name: 'Checking' })
    expect(own.textContent).toContain('Checking')
    const memo = within(own).getByLabelText('Memo')
    expect(memo.closest('[data-part="own-memo"]')).not.toBeNull()
    expect(memo.closest('[style*="grid-column"]')?.getAttribute('style')).toContain(
      `grid-column: ${GRID.description}`,
    )
    expect(within(own).queryByLabelText('Amount')).toBeNull()
    await userEvent.type(memo, 'card 4711')
    expect(form.value.memo).toBe('card 4711')
    expect(form.value.touched).toContain('split')
  })

  it('too much assigned reads "… too much assigned"', () => {
    mountPlain(
      receipt([
        ['groceries', '70.00'],
        ['household', '40.00'],
      ]),
    )
    expect(text(screen.getByRole('status'))).toContain('€10.00 too much assigned')
  })

  it("Enter in the last line's amount adds a line", async () => {
    mountPlain(receipt([['groceries', '70.00']]))
    expect(screen.getAllByRole('group', { name: /^Line / })).toHaveLength(2)
    await userEvent.click(within(line(1)).getByLabelText('Amount'))
    await userEvent.keyboard('{Enter}')
    expect(document.activeElement).toBe(within(line(2)).getByRole('combobox', { name: 'Category' }))
  })

  it('a line can be entered with the opposite direction (refund)', async () => {
    const { form } = mountPlain(receipt([['groceries', '70.00']]))
    await userEvent.click(within(line(2)).getByRole('combobox', { name: 'Category' }))
    await userEvent.keyboard('Household')
    // Note, Category, then the amount (§7.2).
    await userEvent.tab()
    await userEvent.keyboard('+5')
    await flushPromises()
    const refund = form.value.lines.find((l) => l.account === 'household')
    expect(refund?.portion).toEqual({ magnitude: '5.00', direction: 'plus' })
  })

  it('Remove line is in the Tab order after the line amount; removing to one line collapses', async () => {
    const { form } = mountPlain(
      receipt([
        ['groceries', '70.00'],
        ['household', '30.00'],
      ]),
    )
    await userEvent.click(within(line(1)).getByLabelText('Amount'))
    // The line's direction button follows the amount, then the remove button.
    await userEvent.tab()
    await userEvent.tab()
    expect(document.activeElement).toBe(
      within(line(1)).getByRole('button', { name: 'Remove line' }),
    )
    await userEvent.keyboard('{Enter}')
    await flushPromises()
    expect(form.value.lines.map((l) => [l.account, l.portion.magnitude])).toEqual([
      ['household', null],
    ])
  })

  it('a USD line shows the converted field with the suggestion', async () => {
    mountPlain(receipt([['savings-us', '70.00']]))
    flushDebounced()
    await flushPromises()
    const usd = within(line(1)).getByLabelText('Amount in USD')
    expect(val(usd)).toBe('76.09')
    expect(line(1).textContent).toContain('1 USD = 0.92 EUR')
  })
})

function mountExpert(initial: ExpertState) {
  const state = ref(initial)
  const Host = defineComponent({
    setup: () => () =>
      h(ExpertSplitEditor, {
        state: state.value,
        accounts: BOOK,
        language: 'en',
        commodityOf,
        currencies: [EUR, USD],
        layout: 'stacked',
        grid: entryGrid([
          'date',
          'description',
          'category',
          'status',
          'debit',
          'credit',
          'balance',
        ]),
        onEdit: (apply: (s: ExpertState) => ExpertState) => {
          state.value = apply(state.value)
        },
      }),
  })
  render(Host, { global: testGlobal() })
  return { state }
}

describe('ExpertSplitEditor', () => {
  it("FEAT-REGISTER-AC24: the expert editor lists this account's split with Action and R, Debit and Credit", async () => {
    const f = newForm({ account: 'checking', date: '2026-03-01', defaultDirection: 'minus' })
    f.total = { magnitude: '42.50', direction: 'minus' }
    f.lines = [{ ...f.lines[0]!, account: 'groceries' }]
    mountExpert(toExpert(f, EUR.id))
    await flushPromises()
    const first = line(1)
    expect(val(within(first).getByRole('combobox', { name: 'Account' }))).toBe('Checking')
    expect(within(first).getByLabelText('Action')).toBeTruthy()
    expect(within(first).getByText('n')).toBeTruthy()
    expect(val(within(first).getByLabelText('Credit'))).toBe('42.50')
    expect(val(within(first).getByLabelText('Debit'))).toBe('')
    expect(val(within(line(2)).getByLabelText('Debit'))).toBe('42.50')
    expect(screen.getAllByRole('group', { name: /^Line / })).toHaveLength(3)
  })

  it('the expert editor shows Amount for a split in another commodity and the imbalance footer', async () => {
    const f = newForm({ account: 'checking', date: '2026-03-01', defaultDirection: 'minus' })
    f.total = { magnitude: '920.00', direction: 'minus' }
    f.lines = [{ ...f.lines[0]!, account: 'savings-us', converted: '1000.00' }]
    const { state } = mountExpert(toExpert(f, EUR.id))
    await flushPromises()
    expect(val(within(line(2)).getByLabelText('Amount (USD)'))).toBe('1,000.00')
    expect(within(line(1)).queryByLabelText(/^Amount/)).toBeNull()
    expect(screen.getByRole('status').textContent).toContain('Balanced')
    const debit = within(line(2)).getByLabelText('Debit')
    await userEvent.tripleClick(debit)
    await userEvent.keyboard('900')
    await flushPromises()
    expect(state.value.lines[1]?.value).toBe('900.00')
    expect(text(screen.getByRole('status'))).toContain('Imbalance: −€20.00')
  })
})

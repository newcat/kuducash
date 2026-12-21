import { cleanup, screen, waitFor, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import Decimal from 'decimal.js'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { KuduCashError } from '@/api/errors'
import type {
  AccountDto,
  CommodityDto,
  ConversionDto,
  EntryFormDto,
  RegisterEntryDto,
  SaveEntryRequest,
  SuggestConversionRequest,
} from '@/api/generated/types'
import type { MockHandlers } from '@/api/mock'
import { localToday } from '@/api/queries'
import { useCommandRegistry } from '@/commands/registry'
import { resetToasts } from '@/design-system/components/toast'
import { useDraftsStore } from '@/stores/drafts'
import { PREFS_KEY } from '@/stores/prefs'
import { useRegisterFilters } from '@/stores/register-filters'
import { useRegisterSession } from '@/stores/register-session'
import { ACCOUNTS, mountShell, openBookHandlers, settle, stubLayout } from '@/test/shell'

const EUR = 'c-eur'
const USD = 'c-usd'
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
  {
    id: USD,
    namespace: 'CURRENCY',
    symbol: 'USD',
    name: 'US Dollar',
    scale: 2,
    is_currency: true,
    isin: null,
    price_provider: null,
    provider_params: [],
  },
]
const savings = ACCOUNTS.find((a) => a.id === 'savings') as AccountDto
const BOOK: AccountDto[] = [
  ...ACCOUNTS,
  { ...savings, id: 'savings-us', name: 'Savings US', commodity: USD },
  { ...savings, id: 'household', name: 'Household', class: 'expense', kind: 'category' },
  { ...savings, id: 'misc', name: 'Household Misc', class: 'expense', kind: 'category' },
]

/** A saved form as the register shows it afterwards. */
function rowOf(id: string, form: EntryFormDto): RegisterEntryDto {
  const total = form.total.value
  return {
    transaction: {
      id,
      currency: EUR,
      post_date: form.post_date,
      entered_at: '2026-03-01T10:00:00Z',
      number: form.number,
      description: form.description,
      notes: null,
      splits: [],
      void: null,
    },
    amounts: [{ amount: total, commodity: EUR }],
    balance: total,
    status: 'not_reconciled',
    voided_amounts: [],
    lines: [],
    security: null,
  }
}

function book(over: MockHandlers = {}) {
  const saved: SaveEntryRequest[] = []
  const rows: RegisterEntryDto[] = []
  const accounts = [...BOOK]
  /** What undo would take back, newest last: each command is one history entry. */
  const history: string[] = []
  const undone: string[] = []
  const handlers = openBookHandlers({
    list_accounts: (r) => ({ total: accounts.length, offset: r.offset, rows: accounts }),
    create_account: (r) => {
      const a: AccountDto = {
        ...savings,
        id: `new-${r.draft.name.toLowerCase()}`,
        name: r.draft.name,
        class: r.draft.class,
        kind: r.draft.kind ?? 'category',
        parent: r.draft.parent,
        commodity: r.draft.commodity.kind === 'existing' ? r.draft.commodity.id : EUR,
      }
      accounts.push(a)
      history.push(`account:${a.id}`)
      return { seq: history.length, value: a }
    },
    undo: () => {
      const last = history.pop()
      if (last !== undefined) undone.push(last)
      return { seq: history.length, value: { key: 'history.summary.x', params: {} } }
    },
    peek_undo: () =>
      history.length === 0
        ? null
        : { seq: history.length, command: 'x', summary: { key: 'history.summary.x', params: {} } },
    list_commodities: () => ({ total: COMMODITIES.length, offset: 0, rows: COMMODITIES }),
    register_page: (r) => ({
      total: rows.length,
      matched: rows.length,
      offset: r.offset,
      rows: rows.slice(r.offset, r.offset + r.limit),
    }),
    register_position_of: (r) => {
      const i = rows.findIndex((e) => e.transaction.id === r.transaction)
      return i < 0 ? null : i
    },
    save_entry: (r) => {
      saved.push(r)
      const id = `t${String(saved.length)}`
      history.push(`transaction:${id}`)
      rows.unshift(rowOf(id, r.form))
      return {
        seq: saved.length,
        value: { transaction: rowOf(id, r.form).transaction, reconciled_split_changed: false },
      }
    },
    suggest_conversion: () => null,
    ...over,
  })
  return { handlers, saved, rows, accounts, undone }
}

async function open(path: string, h: MockHandlers) {
  const mounted = await mountShell({ path, handlers: h })
  await settle()
  return mounted
}

/** The value of a field found by its label or role. */
const val = (el: Element) => (el as HTMLInputElement).value

const entryRow = () => screen.getByRole('group', { name: 'New transaction' })
const field = (name: string) => within(entryRow()).getByLabelText(name)
const description = () =>
  within(entryRow()).queryByRole('combobox', { name: 'Description' }) ??
  within(entryRow()).getByRole('textbox', { name: 'Description' })
const category = () => within(entryRow()).getByRole('combobox', { name: 'Category' })
const amount = () => field('Amount')
/** Ends the pause of every debounce (src/test/debounce.ts). */
const debounce = settle

/** A QuickFill source as the core returns it. */
function source(over: Partial<EntryFormDto> = {}): EntryFormDto {
  return {
    transaction: null,
    account: 'checking',
    currency: null,
    sign: 'plain',
    post_date: '2020-01-01',
    number: null,
    description: 'REWE Markt',
    total: { value: '-42.50', amount: null },
    memo: 'card',
    notes: 'weekly',
    lines: [
      {
        split: null,
        account: 'groceries',
        memo: 'milk',
        portion: { value: '-42.50', amount: null },
      },
    ],
    ...over,
  }
}

function quickfillBook(form: EntryFormDto = source()) {
  return book({
    description_suggestions: (r) =>
      'REWE Markt'.toLowerCase().startsWith(r.query.toLowerCase()) ? ['REWE Markt'] : [],
    quickfill: () => form,
  })
}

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

describe('entry row', () => {
  it('FEAT-RECONCILE-AC9: `cleared` is sent with save_entry only when set (the register sends false)', async () => {
    const { handlers, saved } = book()
    await open('/accounts/checking', handlers)
    await userEvent.click(description())
    await userEvent.keyboard('Bakery')
    await userEvent.tab()
    await userEvent.keyboard('Groceries')
    await userEvent.tab()
    await userEvent.keyboard('3.20{Enter}')
    await settle()
    expect(saved.map((r) => r.cleared)).toEqual([false])
  })

  it('FEAT-REGISTER-AC1: the empty state offers Add transaction, which focuses the entry row', async () => {
    const { handlers } = book()
    await open('/accounts/checking', handlers)
    expect(screen.getByText('No transactions yet.')).toBeTruthy()
    const buttons = screen.getAllByRole('button', { name: 'Add transaction' })
    expect(buttons.length).toBeGreaterThanOrEqual(2)
    await userEvent.click(buttons.at(-1) as HTMLElement)
    expect(document.activeElement).toBe(description())
  })

  it('FEAT-REGISTER-AC2: N, "REWE Markt", Tab, "Groceries", Tab, "42,50", Enter in de-DE saves the form and refocuses Description with the date kept', async () => {
    localStorage.setItem(PREFS_KEY, JSON.stringify({ formats: 'de-DE' }))
    const { handlers, saved } = book()
    const { client } = await open('/accounts/checking', handlers)
    ;(document.activeElement as HTMLElement | null)?.blur()
    await userEvent.keyboard('n')
    await settle()
    expect(document.activeElement).toBe(description())
    await userEvent.keyboard('REWE Markt')
    await userEvent.tab()
    expect(document.activeElement).toBe(category())
    await userEvent.keyboard('Groceries')
    await userEvent.tab()
    expect(document.activeElement).toBe(amount())
    await userEvent.keyboard('42,50{Enter}')
    await settle()
    expect(saved).toHaveLength(1)
    expect(saved[0]?.form).toEqual<EntryFormDto>({
      transaction: null,
      account: 'checking',
      currency: null,
      sign: 'plain',
      post_date: localToday(),
      number: null,
      description: 'REWE Markt',
      total: { value: '-42.50', amount: null },
      memo: '',
      notes: '',
      lines: [
        { split: null, account: 'groceries', memo: '', portion: { value: '-42.50', amount: null } },
      ],
    })
    expect(document.activeElement).toBe(description())
    expect((description() as HTMLInputElement).value).toBe('')
    expect(screen.getByRole('grid').textContent).toContain('42,50')
    expect(screen.queryByRole('status')?.textContent ?? '').not.toContain('Saved')
    expect(client.calls.filter((c) => c.name === 'save_entry')).toHaveLength(1)
  })

  it('FEAT-REGISTER-AC3: "+2400" with Salary switches the direction to Money in and saves +2400.00', async () => {
    const { handlers, saved } = book()
    await open('/accounts/checking', handlers)
    await userEvent.click(description())
    await userEvent.keyboard('Salary November')
    await userEvent.tab()
    await userEvent.keyboard('Salary')
    await userEvent.tab()
    await userEvent.keyboard('+2400')
    await userEvent.tab()
    const moneyIn = within(entryRow()).getByRole('radio', { name: 'Money in' })
    expect(moneyIn.getAttribute('aria-checked')).toBe('true')
    expect((amount() as HTMLInputElement).value).toBe('+2,400.00')
    await userEvent.click(amount())
    await userEvent.keyboard('{Enter}')
    await settle()
    expect(saved[0]?.form.total).toEqual({ value: '2400.00', amount: null })
    expect(saved[0]?.form.lines[0]?.account).toBe('salary')
  })

  it('FEAT-REGISTER-AC4: a credit card entry defaults to Charge; 20 saves total -20.00', async () => {
    const { handlers, saved } = book()
    await open('/accounts/card', handlers)
    expect(
      within(entryRow()).getByRole('radio', { name: 'Charge' }).getAttribute('aria-checked'),
    ).toBe('true')
    await userEvent.click(description())
    await userEvent.keyboard('Shop')
    await userEvent.tab()
    await userEvent.keyboard('Groceries')
    await userEvent.tab()
    await userEvent.keyboard('20.00{Enter}')
    await settle()
    expect(saved[0]?.form.total).toEqual({ value: '-20.00', amount: null })
  })

  it('a second Enter while the first save is still on its way saves nothing more (final review)', async () => {
    let release: () => void = () => undefined
    const answered = new Promise<void>((r) => {
      release = r
    })
    const base = book()
    const handlers: MockHandlers = {
      ...base.handlers,
      save_entry: async (r) => {
        await answered
        return (base.handlers.save_entry as NonNullable<MockHandlers['save_entry']>)(r)
      },
    }
    await open('/accounts/checking', handlers)
    await userEvent.click(description())
    await userEvent.keyboard('Shop')
    await userEvent.tab()
    await userEvent.keyboard('Groceries')
    await userEvent.tab()
    await userEvent.keyboard('20.00{Enter}')
    await userEvent.keyboard('{Enter}')
    release()
    await settle()
    expect(base.saved).toHaveLength(1)
  })

  it('UX-APP-SHELL 4.6: a new entry left unfinished survives navigating to another account and back (final review)', async () => {
    const { handlers, saved } = book()
    const { router } = await open('/accounts/checking', handlers)
    await userEvent.click(description())
    await userEvent.keyboard('Half typed')
    await userEvent.tab()
    await router.push('/accounts/savings')
    await settle()
    expect(useDraftsStore().accountsWithDrafts.has('checking')).toBe(true)
    await router.push('/accounts/checking')
    await settle()
    expect(val(description())).toBe('Half typed')
    expect(saved).toHaveLength(0)
    // Shown again, the entry row holds it; leaving again keeps it again.
    expect(useDraftsStore().count).toBe(0)
  })

  it('after Enter saves, the next entry starts with an empty amount (final review)', async () => {
    const { handlers, saved } = book()
    await open('/accounts/card', handlers)
    await userEvent.click(description())
    await userEvent.keyboard('Shop')
    await userEvent.tab()
    await userEvent.keyboard('Groceries')
    await userEvent.tab()
    await userEvent.keyboard('20.00{Enter}')
    await settle()
    expect(saved).toHaveLength(1)
    expect(val(amount())).toBe('')
    await userEvent.keyboard('Next{Enter}')
    await settle()
    expect(saved).toHaveLength(1)
    expect(entryRow().textContent).toContain('Enter an amount.')
  })

  it('the date defaults to the last date entered in this register this session, else today', async () => {
    const { handlers, saved } = book()
    const { router } = await open('/overview', handlers)
    useRegisterSession().rememberDate('checking', '2026-01-15')
    await router.push('/accounts/checking')
    await settle()
    await userEvent.click(description())
    await userEvent.keyboard('Old receipt')
    await userEvent.tab()
    await userEvent.keyboard('Groceries')
    await userEvent.tab()
    await userEvent.keyboard('5{Enter}')
    await settle()
    expect(saved[0]?.form.post_date).toBe('2026-01-15')
    await router.push('/accounts/savings')
    await settle()
    await userEvent.click(description())
    await userEvent.keyboard('New')
    await userEvent.tab()
    await userEvent.keyboard('Groceries')
    await userEvent.tab()
    await userEvent.keyboard('5{Enter}')
    await settle()
    expect(saved[1]?.form.post_date).toBe(localToday())
  })

  it('FEAT-REGISTER-AC10: choosing Savings US shows "Amount in USD" pre-filled with 1.000,00 and the rate label; Enter saves amount 1000.00', async () => {
    localStorage.setItem(PREFS_KEY, JSON.stringify({ formats: 'de-DE' }))
    const asked: SuggestConversionRequest[] = []
    const { handlers, saved } = book({
      suggest_conversion: (r): ConversionDto => {
        asked.push(r)
        return { rate: '0.92', rate_date: '2026-11-20', value: '920.00', amount: '1000.00' }
      },
    })
    await open('/accounts/checking', handlers)
    await userEvent.click(description())
    await userEvent.keyboard('Transfer')
    await userEvent.tab()
    await userEvent.keyboard('Savings US')
    await userEvent.tab()
    await userEvent.keyboard('920')
    await waitFor(() => {
      expect(val(field('Amount in USD'))).toBe('1.000,00')
    })
    expect(entryRow().textContent).toContain('1 USD = 0,92 EUR')
    expect(entryRow().textContent).toContain('20. Nov. 2026')
    expect(asked.at(-1)).toMatchObject({
      commodity: USD,
      currency: EUR,
      value: '920.00',
      amount: null,
    })
    await userEvent.click(amount())
    await userEvent.keyboard('{Enter}')
    await settle()
    expect(saved[0]?.form.lines[0]?.portion).toEqual({ value: '-920.00', amount: '-1000.00' })
  })

  it('FEAT-REGISTER-AC10: without a price the USD field is empty and Enter shows "Enter the amount in USD."', async () => {
    const { handlers, saved } = book()
    await open('/accounts/checking', handlers)
    await userEvent.click(description())
    await userEvent.keyboard('Transfer')
    await userEvent.tab()
    await userEvent.keyboard('Savings US')
    await userEvent.tab()
    await userEvent.keyboard('920')
    // The field appears once the account is chosen; no price means it stays empty.
    const usd = await waitFor(() => field('Amount in USD'))
    await debounce()
    await settle()
    expect(val(usd)).toBe('')
    await userEvent.keyboard('{Enter}')
    await settle()
    expect(saved).toHaveLength(0)
    expect(entryRow().textContent).toContain('Enter the amount in USD.')
  })

  it('the converted field follows the amount until typed into', async () => {
    const { handlers } = book({
      suggest_conversion: (r): ConversionDto => {
        const value = r.value ?? '0'
        const amount = new Decimal(value).div('0.92').toFixed(2)
        return { rate: '0.92', rate_date: '2026-11-20', value, amount }
      },
    })
    await open('/accounts/checking', handlers)
    await userEvent.click(description())
    await userEvent.keyboard('Transfer')
    await userEvent.tab()
    await userEvent.keyboard('Savings US')
    await userEvent.tab()
    await userEvent.keyboard('920')
    const usd = () => field('Amount in USD') as HTMLInputElement
    await waitFor(() => {
      expect(usd().value).toBe('1,000.00')
    })
    await userEvent.tripleClick(amount())
    await userEvent.keyboard('460')
    await waitFor(() => {
      expect(usd().value).toBe('500.00')
    })
    await userEvent.tripleClick(usd())
    await userEvent.keyboard('550')
    await userEvent.tab()
    await userEvent.tripleClick(amount())
    await userEvent.keyboard('920')
    await debounce()
    await settle()
    expect(usd().value).toBe('550.00')
    // 920 / 550 = 1.672727…, six significant digits.
    expect(entryRow().textContent).toContain('1 USD = 1.67273 EUR')
  })

  it('validation: Enter without an amount shows "Enter an amount."; without a category "Choose a category or account."', async () => {
    const { handlers, saved } = book()
    await open('/accounts/checking', handlers)
    await userEvent.click(description())
    await userEvent.keyboard('Nothing{Enter}')
    await settle()
    expect(saved).toHaveLength(0)
    expect(entryRow().textContent).toContain('Enter an amount.')
    expect(entryRow().textContent).toContain('Choose a category or account.')
  })

  it('a zero amount saves with the hint "This transaction has no amount."', async () => {
    const { handlers, saved } = book()
    await open('/accounts/checking', handlers)
    await userEvent.click(description())
    await userEvent.keyboard('Zero')
    await userEvent.tab()
    await userEvent.keyboard('Groceries')
    await userEvent.tab()
    await userEvent.keyboard('0')
    expect(entryRow().textContent).toContain('This transaction has no amount.')
    await userEvent.keyboard('{Enter}')
    await settle()
    expect(saved[0]?.form.total.value).toBe('0.00')
  })

  it("Enter on an open category list picks the option and doesn't save", async () => {
    const { handlers, saved } = book()
    await open('/accounts/checking', handlers)
    await userEvent.click(description())
    await userEvent.keyboard('Shop')
    await userEvent.tab()
    await userEvent.keyboard('Groceries{Enter}')
    await settle()
    expect(saved).toHaveLength(0)
    await waitFor(() => {
      expect(val(category())).toBe('Groceries')
    })
    await userEvent.click(amount())
    await userEvent.keyboard('3{Enter}')
    await settle()
    expect(saved).toHaveLength(1)
  })

  it('FEAT-REGISTER-AC21: a placeholder register shows a required Account field; Enter without it shows the error', async () => {
    const { handlers, saved } = book()
    await open('/accounts/food', handlers)
    const account = within(entryRow()).getByRole('combobox', { name: 'Account' })
    await userEvent.click(description())
    await userEvent.keyboard('Lunch')
    await userEvent.tab()
    await userEvent.keyboard('Cash')
    await userEvent.tab()
    await userEvent.keyboard('8{Enter}')
    await settle()
    expect(saved).toHaveLength(0)
    expect(entryRow().textContent).toContain('Choose which account this is for.')
    await userEvent.click(account)
    await userEvent.keyboard('Groceries')
    await userEvent.tab()
    await userEvent.click(amount())
    await userEvent.keyboard('{Enter}')
    await settle()
    expect(saved[0]?.form.account).toBe('groceries')
  })

  it('FEAT-REGISTER-AC23: saving last year\'s transaction under "This month" shows the hidden toast; Show clears the filter and selects it', async () => {
    const { handlers } = book({ register_position_of: (r) => (r.query.filter === null ? 0 : null) })
    const { router } = await open('/overview', handlers)
    useRegisterSession().rememberDate('checking', '2025-03-01')
    useRegisterFilters().set('checking', {
      period: 'this_month',
      custom: { from: null, to: null },
      text: '',
      status: null,
    })
    await router.push('/accounts/checking')
    await settle()
    await userEvent.click(description())
    await userEvent.keyboard('Old')
    await userEvent.tab()
    await userEvent.keyboard('Groceries')
    await userEvent.tab()
    await userEvent.keyboard('5{Enter}')
    await settle()
    expect(screen.getByText("Saved. It's hidden by the current filter.")).toBeTruthy()
    await userEvent.click(screen.getByRole('button', { name: 'Show' }))
    await settle()
    expect(useRegisterFilters().get('checking').period).toBe('all')
    expect(router.currentRoute.value.path).toBe('/accounts/checking/transactions/t1')
  })

  it('a core error keeps the row in edit state with the message inline', async () => {
    const { handlers } = book({
      save_entry: () => {
        throw new KuduCashError('entry.unassigned')
      },
    })
    await open('/accounts/checking', handlers)
    await userEvent.click(description())
    await userEvent.keyboard('Shop')
    await userEvent.tab()
    await userEvent.keyboard('Groceries')
    await userEvent.tab()
    await userEvent.keyboard('5{Enter}')
    await settle()
    expect(entryRow().textContent).toContain("The lines don't add up to the total.")
    expect((description() as HTMLInputElement).value).toBe('Shop')
  })

  it('oldest first puts the entry row below the table', async () => {
    localStorage.setItem(PREFS_KEY, JSON.stringify({ registerOrder: 'oldest_first' }))
    const { handlers, rows } = book()
    rows.push(
      rowOf('t0', {
        transaction: null,
        account: 'checking',
        currency: null,
        sign: 'plain',
        post_date: '2026-03-01',
        number: null,
        description: 'Existing',
        total: { value: '-1.00', amount: null },
        memo: '',
        notes: '',
        lines: [],
      }),
    )
    await open('/accounts/checking', handlers)
    const position = screen.getByRole('grid').compareDocumentPosition(entryRow())
    expect(position & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
  })

  it('N from another view opens the last register and focuses its entry row; with none it is unavailable', async () => {
    const { handlers } = book()
    // Overview offers a fallback of its own (FEAT-OVERVIEW-AC11), so use a view that doesn't.
    const { router } = await open('/settings', handlers)
    const cmd = useCommandRegistry().byId('transaction.new')
    expect(cmd?.available()).toBe(false)
    expect(cmd?.unavailableReason?.()).toBe('register.entry.no_register')
    useRegisterSession().shown('savings')
    expect(cmd?.available()).toBe(true)
    ;(document.activeElement as HTMLElement | null)?.blur()
    await userEvent.keyboard('n')
    await settle()
    expect(router.currentRoute.value.path).toBe('/accounts/savings')
    expect(document.activeElement).toBe(description())
  })

  it('FEAT-OVERVIEW-AC11: with a register shown earlier, Add transaction opens it with a new entry', async () => {
    const { handlers } = book()
    const { router } = await open('/overview', handlers)
    useRegisterSession().shown('checking')
    useRegisterSession().setOverviewFallback({ kind: 'register', account: 'savings' })
    void useCommandRegistry().byId('transaction.new')?.run()
    await settle()
    expect(router.currentRoute.value.path).toBe('/accounts/checking')
    expect(useRegisterSession().pendingNew).toBe(false)
    expect(document.activeElement).toBe(description())
  })

  it("FEAT-OVERVIEW-AC11: with none shown, the first Asset account's register opens with a new entry", async () => {
    const { handlers } = book()
    const { router } = await open('/overview', handlers)
    useRegisterSession().setOverviewFallback({ kind: 'register', account: 'savings' })
    const cmd = useCommandRegistry().byId('transaction.new')
    expect(cmd?.available()).toBe(true)
    void cmd?.run()
    await settle()
    expect(router.currentRoute.value.path).toBe('/accounts/savings')
    expect(document.activeElement).toBe(description())
  })

  it('FEAT-OVERVIEW-AC10: with no Asset account the command reads Add an account and opens the Add account dialog', async () => {
    const { handlers } = book()
    await open('/overview', handlers)
    useRegisterSession().setOverviewFallback({ kind: 'add_account' })
    const cmd = useCommandRegistry().byId('transaction.new')
    expect(cmd?.available()).toBe(true)
    expect(cmd?.label).toBe('command.account.add_an_account')
    void cmd?.run()
    await settle()
    expect(screen.getByRole('dialog', { name: /add account/i })).toBeTruthy()
  })

  it('the Number field appears in expert mode or when the register has numbers', async () => {
    const { handlers } = book()
    await open('/accounts/checking', handlers)
    expect(within(entryRow()).queryByLabelText('Number')).toBeNull()
    cleanup()
    localStorage.setItem(PREFS_KEY, JSON.stringify({ expert: true }))
    await open('/accounts/checking', book().handlers)
    expect(within(entryRow()).getByLabelText('Number')).toBeTruthy()
    cleanup()
    localStorage.clear()
    const numbered = book({
      register_summary: () => ({
        balance: [{ amount: '0.00', commodity: EUR }],
        cleared: [{ amount: '0.00', commodity: EUR }],
        including_upcoming: null,
        has_numbers: true,
        mixed: false,
      }),
    })
    await open('/accounts/checking', numbered.handlers)
    expect(within(entryRow()).getByLabelText('Number')).toBeTruthy()
  })

  it('FEAT-REGISTER-AC42: Add note, Shift+Enter, Enter saves the notes with a line break and empty memos', async () => {
    const { handlers, saved } = book()
    await open('/accounts/checking', handlers)
    await userEvent.click(description())
    await userEvent.keyboard('REWE Markt')
    await userEvent.tab()
    await userEvent.keyboard('Groceries')
    await userEvent.tab()
    await userEvent.keyboard('42.50')
    await userEvent.click(within(entryRow()).getByRole('button', { name: 'Add note' }))
    await settle()
    await userEvent.keyboard('Weekly{Shift>}{Enter}{/Shift}shop')
    expect(saved).toHaveLength(0)
    expect((field('Note') as HTMLTextAreaElement).value).toBe('Weekly\nshop')
    await userEvent.keyboard('{Enter}')
    await settle()
    expect(saved).toHaveLength(1)
    expect(saved[0]?.form).toMatchObject({
      notes: 'Weekly\nshop',
      memo: '',
      lines: [{ account: 'groceries', memo: '' }],
    })
  })

  describe('QuickFill', () => {
    it('FEAT-REGISTER-AC38: "rew" suggests "REWE Markt"; accepting it fills Groceries, 42,50, Money out, the note "weekly" and the memos, keeps the date, and selects the amount', async () => {
      localStorage.setItem(PREFS_KEY, JSON.stringify({ formats: 'de-DE' }))
      const { handlers, saved } = quickfillBook()
      await open('/accounts/checking', handlers)
      await userEvent.click(description())
      await userEvent.keyboard('rew')
      await userEvent.click(await screen.findByRole('option', { name: 'REWE Markt' }))
      await settle()
      expect((category() as HTMLInputElement).value).toBe('Groceries')
      const amt = amount() as HTMLInputElement
      expect(document.activeElement).toBe(amt)
      expect(amt.value).toBe('−42,50')
      expect(amt.selectionStart).toBe(0)
      expect(amt.selectionEnd).toBe(amt.value.length)
      expect(
        within(entryRow()).getByRole('radio', { name: 'Money out' }).getAttribute('aria-checked'),
      ).toBe('true')
      expect((field('Note') as HTMLInputElement).value).toBe('weekly')
      await userEvent.keyboard('{Enter}')
      await settle()
      expect(saved[0]?.form).toMatchObject({
        post_date: localToday(),
        description: 'REWE Markt',
        total: { value: '-42.50' },
        memo: 'card',
        notes: 'weekly',
        lines: [{ account: 'groceries', memo: 'milk', portion: { value: '-42.50' } }],
      })
    })

    it("FEAT-REGISTER-AC38: an amount typed first isn't overwritten", async () => {
      const { handlers, saved } = quickfillBook()
      await open('/accounts/checking', handlers)
      await userEvent.click(amount())
      await userEvent.keyboard('10')
      await userEvent.click(description())
      await userEvent.keyboard('rew')
      await userEvent.click(await screen.findByRole('option', { name: 'REWE Markt' }))
      await settle()
      await userEvent.keyboard('{Enter}')
      await settle()
      expect(saved[0]?.form.total.value).toBe('-10.00')
      expect(saved[0]?.form.lines[0]?.account).toBe('groceries')
    })

    it("a touched-then-cleared amount isn't overwritten", async () => {
      const { handlers } = quickfillBook()
      await open('/accounts/checking', handlers)
      await userEvent.click(amount())
      await userEvent.keyboard('10{Backspace}{Backspace}')
      await userEvent.click(description())
      await userEvent.keyboard('rew')
      await userEvent.click(await screen.findByRole('option', { name: 'REWE Markt' }))
      await settle()
      expect((amount() as HTMLInputElement).value).toBe('')
      expect((category() as HTMLInputElement).value).toBe('Groceries')
    })

    it('FEAT-REGISTER-AC7: a three-split source fills lines 70.00 and 30.00', async () => {
      const { handlers, saved } = quickfillBook(
        source({
          description: 'IKEA',
          total: { value: '-100.00', amount: null },
          memo: '',
          notes: '',
          lines: [
            {
              split: null,
              account: 'groceries',
              memo: '',
              portion: { value: '-70.00', amount: null },
            },
            { split: null, account: 'cash', memo: '', portion: { value: '-30.00', amount: null } },
          ],
        }),
      )
      await open('/accounts/checking', handlers)
      await userEvent.click(description())
      await userEvent.keyboard('rew')
      await userEvent.click(await screen.findByRole('option', { name: 'REWE Markt' }))
      await settle()
      await userEvent.keyboard('{Enter}')
      await settle()
      expect(saved[0]?.form.lines.map((l) => [l.account, l.portion.value])).toEqual([
        ['groceries', '-70.00'],
        ['cash', '-30.00'],
      ])
    })

    it('Tab on a highlighted suggestion accepts it', async () => {
      const { client } = await open('/accounts/checking', quickfillBook().handlers)
      await userEvent.click(description())
      await userEvent.keyboard('rew')
      await screen.findByRole('option', { name: 'REWE Markt' })
      await userEvent.keyboard('{ArrowDown}{Tab}')
      await settle()
      expect((description() as HTMLInputElement).value).toBe('REWE Markt')
      expect(client.calls.some((c) => c.name === 'quickfill')).toBe(true)
    })

    it('FEAT-REGISTER-AC38: an amount replaced in one go after Tab picked a suggestion is what saves', async () => {
      const { handlers, saved } = quickfillBook()
      await open('/accounts/checking', handlers)
      await userEvent.click(description())
      await userEvent.keyboard('REWE')
      await screen.findByRole('option', { name: 'REWE Markt' })
      await userEvent.keyboard('{Tab}')
      await settle()
      const amt = amount() as HTMLInputElement
      expect(document.activeElement).toBe(amt)
      // As a browser's autofill or a paste over the selection: one input event.
      amt.value = '20,00'
      amt.dispatchEvent(
        new InputEvent('input', { bubbles: true, inputType: 'insertReplacementText' }),
      )
      await userEvent.keyboard('{Enter}')
      await settle()
      expect(saved[0]?.form.total.value).toBe('-20.00')
    })

    it('suggestions are debounced: typing "rewe" quickly sends one request', async () => {
      const { handlers } = quickfillBook()
      const { client } = await open('/accounts/checking', handlers)
      await userEvent.click(description())
      await userEvent.keyboard('rewe')
      const asked = () => client.calls.filter((c) => c.name === 'description_suggestions')
      await waitFor(() => {
        expect(asked().length).toBeGreaterThan(0)
      })
      await debounce()
      expect(asked()).toHaveLength(1)
      expect(asked()[0]?.request).toMatchObject({ account: 'checking', query: 'rewe', limit: 8 })
    })

    it('with "Suggest from previous transactions" off, no suggestions are requested', async () => {
      localStorage.setItem(PREFS_KEY, JSON.stringify({ quickFill: false }))
      const { handlers } = quickfillBook()
      const { client } = await open('/accounts/checking', handlers)
      expect(within(entryRow()).getByRole('textbox', { name: 'Description' })).toBeTruthy()
      await userEvent.click(description())
      await userEvent.keyboard('rewe')
      await debounce()
      await settle()
      expect(client.calls.some((c) => c.name === 'description_suggestions')).toBe(false)
    })
  })

  describe('split editor', () => {
    /** save_entry as the core answers it: lines that don't add up are refused. */
    function balancedBook() {
      return book({
        save_entry: (r) => {
          const rest = r.form.lines.reduce(
            (acc, l) => acc.minus(l.portion.value),
            new Decimal(r.form.total.value),
          )
          if (!rest.isZero()) throw new KuduCashError('entry.unassigned')
          return {
            seq: 1,
            value: {
              transaction: rowOf('t1', r.form).transaction,
              reconciled_split_changed: false,
            },
          }
        },
      })
    }
    const line = (n: number) => within(entryRow()).getByRole('group', { name: `Line ${String(n)}` })
    const lineCategory = (n: number) => within(line(n)).getByRole('combobox', { name: 'Category' })
    const lineAmount = (n: number) => within(line(n)).getByLabelText('Amount')

    it('FEAT-REGISTER-AC8: Enter with 12,00 left shows the error and Put the rest in…; Household Misc adds 12,00; Enter saves four splits', async () => {
      localStorage.setItem(PREFS_KEY, JSON.stringify({ formats: 'de-DE' }))
      const { handlers } = balancedBook()
      const { client } = await open('/accounts/checking', handlers)
      await userEvent.click(description())
      await userEvent.keyboard('IKEA')
      await userEvent.tab()
      await userEvent.keyboard('Groceries')
      await userEvent.tab()
      await userEvent.keyboard('100')
      await userEvent.click(within(entryRow()).getByRole('button', { name: 'Split' }))
      await settle()
      await userEvent.tripleClick(lineAmount(1))
      await userEvent.keyboard('70')
      await userEvent.click(lineCategory(2))
      await userEvent.keyboard('Household')
      await userEvent.tab()
      await userEvent.click(lineAmount(2))
      await userEvent.keyboard('18')
      await waitFor(() => {
        expect(entryRow().textContent.replace(/[\u00a0\u202f]/g, ' ')).toContain(
          '12,00 € left to assign',
        )
      })
      await userEvent.click(description())
      await userEvent.keyboard('{Enter}')
      await settle()
      expect(entryRow().textContent.replace(/[\u00a0\u202f]/g, ' ')).toContain(
        'Assign the remaining 12,00 €, or change the total.',
      )
      await userEvent.click(within(entryRow()).getByRole('button', { name: 'Put the rest in…' }))
      await settle()
      expect(document.activeElement).toBe(lineCategory(3))
      await userEvent.keyboard('Household Misc{Enter}')
      await settle()
      await userEvent.keyboard('{Enter}')
      await settle()
      const saves = client.calls.filter((c) => c.name === 'save_entry')
      expect(saves).toHaveLength(2)
      const last = saves[1]?.request as SaveEntryRequest
      expect(last.form.total.value).toBe('-100.00')
      expect(last.form.lines.map((l) => [l.account, l.portion.value])).toEqual([
        ['groceries', '-70.00'],
        ['household', '-18.00'],
        // The rest as the preview computed it; the core takes any scale up to the currency's.
        ['misc', '-12'],
      ])
    })

    it('FEAT-REGISTER-AC24: in expert mode, Edit splits lists Checking and saves through create_transaction with Debit positive and Credit negative', async () => {
      localStorage.setItem(PREFS_KEY, JSON.stringify({ expert: true }))
      const created: unknown[] = []
      const { handlers, saved } = book({
        create_transaction: (r) => {
          created.push(r)
          return {
            seq: 1,
            value: rowOf('t1', { ...source(), description: r.draft.description }).transaction,
          }
        },
      })
      await open('/accounts/checking', handlers)
      await userEvent.click(description())
      await userEvent.keyboard('Lunch')
      await userEvent.tab()
      await userEvent.keyboard('Groceries')
      await userEvent.tab()
      await userEvent.keyboard('12.50')
      await userEvent.click(within(entryRow()).getByRole('radio', { name: 'Credit' }))
      await userEvent.click(within(entryRow()).getByRole('button', { name: 'Edit splits' }))
      await settle()
      expect(val(within(line(1)).getByRole('combobox', { name: 'Account' }))).toBe('Checking')
      expect(within(line(1)).getByLabelText('Action')).toBeTruthy()
      await userEvent.click(within(line(1)).getByLabelText('Action'))
      await userEvent.keyboard('ATM{Enter}')
      await settle()
      expect(saved).toHaveLength(0)
      expect(created[0]).toMatchObject({
        draft: {
          currency: EUR,
          description: 'Lunch',
          splits: [
            { account: 'checking', value: '-12.50', amount: '-12.50', action: 'ATM' },
            { account: 'groceries', value: '12.50', amount: '12.50', action: null },
          ],
        },
      })
    })

    it('FEAT-REGISTER-AC27: the split editor is usable by keyboard only: open, fill two lines, remove one, save', async () => {
      const { handlers } = balancedBook()
      const { client } = await open('/accounts/checking', handlers)
      ;(document.activeElement as HTMLElement | null)?.blur()
      await userEvent.keyboard('n')
      await settle()
      await userEvent.keyboard('Shop')
      await userEvent.tab()
      await userEvent.keyboard('Groceries')
      await userEvent.tab()
      await userEvent.keyboard('50')
      // Amount, the direction control, then Split.
      await userEvent.tab()
      await userEvent.tab()
      expect(document.activeElement).toBe(within(entryRow()).getByRole('button', { name: 'Split' }))
      await userEvent.keyboard('{Enter}')
      await settle()
      expect(document.activeElement).toBe(lineCategory(1))
      // The line's note comes before its category (§7.2), so the amount follows directly.
      await userEvent.tab()
      expect(document.activeElement).toBe(lineAmount(1))
      await userEvent.keyboard('{Control>}a{/Control}30{Enter}')
      await settle()
      expect(document.activeElement).toBe(lineCategory(2))
      await userEvent.keyboard('Cash')
      await userEvent.tab()
      await userEvent.keyboard('20')
      // The line's direction button, then Remove line.
      await userEvent.tab()
      await userEvent.tab()
      expect(document.activeElement).toBe(
        within(line(2)).getByRole('button', { name: 'Remove line' }),
      )
      await userEvent.keyboard('{Enter}')
      await settle()
      // Down to one line: the simple row is back, its category keeps Groceries.
      expect(within(entryRow()).queryByRole('group', { name: 'Line 1' })).toBeNull()
      await userEvent.click(description())
      await userEvent.keyboard('{Enter}')
      const saves = () => client.calls.filter((c) => c.name === 'save_entry')
      await waitFor(() => {
        expect(saves()).not.toHaveLength(0)
      })
      expect((saves().at(-1)?.request as SaveEntryRequest).form.lines).toEqual([
        { split: null, account: 'groceries', memo: '', portion: { value: '-50.00', amount: null } },
      ])
    })
  })

  describe('create a category', () => {
    it('FEAT-REGISTER-AC20: "Coffee" with Money out offers Create category \'Coffee\'; choosing it creates a top-level Expense category in EUR and selects it', async () => {
      const { handlers } = book()
      const { client } = await open('/accounts/checking', handlers)
      await userEvent.click(description())
      await userEvent.keyboard('Café')
      await userEvent.tab()
      await userEvent.keyboard('Coffee')
      const options = await screen.findAllByRole('option')
      expect(options.map((o) => o.textContent.trim())).toEqual([
        "Create category 'Coffee'",
        'Create category…',
      ])
      await userEvent.click(options[0] as HTMLElement)
      await settle()
      const calls = client.calls.filter((c) => c.name === 'create_account')
      expect(calls).toHaveLength(1)
      expect(calls[0]?.request).toEqual({
        draft: {
          name: 'Coffee',
          class: 'expense',
          kind: 'category',
          commodity: { kind: 'existing', id: EUR },
          parent: null,
          placeholder: false,
          hidden: false,
          code: null,
          description: null,
          notes: null,
          statement_ref: null,
        },
        starting_balance: null,
      })
      await waitFor(() => {
        expect(val(category())).toBe('Coffee')
      })
      expect(document.activeElement).toBe(category())
    })

    it('FEAT-REGISTER-AC20: after saving, the first Undo removes the transaction and the second the category', async () => {
      const { handlers, saved, undone } = book()
      await open('/accounts/checking', handlers)
      await userEvent.click(description())
      await userEvent.keyboard('Café')
      await userEvent.tab()
      await userEvent.keyboard('Coffee')
      await userEvent.click((await screen.findAllByRole('option'))[0] as HTMLElement)
      await settle()
      await userEvent.click(amount())
      await userEvent.keyboard('3.50{Enter}')
      await waitFor(() => {
        expect(saved).toHaveLength(1)
      })
      expect(saved[0]?.form.lines[0]?.account).toBe('new-coffee')
      const undo = () => useCommandRegistry().byId('history.undo')?.run()
      await undo()
      await settle()
      await undo()
      await settle()
      expect(undone).toEqual(['transaction:t1', 'account:new-coffee'])
    })

    it('FEAT-REGISTER-AC9: only the create action calls create_account', async () => {
      const { handlers } = quickfillBook()
      const { client } = await open('/accounts/checking', handlers)
      const created = () => client.calls.filter((c) => c.name === 'create_account')
      // A plain entry with a category typed that matches nothing, left with Tab.
      await userEvent.click(description())
      await userEvent.keyboard('Café')
      await userEvent.tab()
      await userEvent.keyboard('Coffee')
      await userEvent.tab()
      await userEvent.keyboard('3{Enter}')
      await settle()
      // The category stayed empty, so nothing saved. QuickFill, then a split with a line
      // typed the same way.
      await userEvent.tripleClick(description())
      await userEvent.keyboard('rew')
      await userEvent.click(await screen.findByRole('option', { name: 'REWE Markt' }))
      await settle()
      await userEvent.click(within(entryRow()).getByRole('button', { name: 'Split' }))
      await settle()
      const line2 = within(entryRow()).getByRole('group', { name: 'Line 2' })
      await userEvent.click(within(line2).getByRole('combobox', { name: 'Category' }))
      await userEvent.keyboard('Tea')
      await userEvent.tab()
      await userEvent.click(description())
      await userEvent.keyboard('{Enter}')
      await settle()
      expect(created()).toHaveLength(0)
      // The explicit action, and only it, creates.
      await userEvent.click(category())
      await userEvent.keyboard('Tea')
      await userEvent.click(await screen.findByRole('option', { name: "Create category 'Tea'" }))
      await settle()
      expect(created()).toHaveLength(1)
    })

    it('Create category… opens the account dialog in category mode with the name, and returns to the entry with it selected', async () => {
      const { handlers } = book()
      await open('/accounts/checking', handlers)
      await userEvent.click(description())
      await userEvent.keyboard('Café')
      await userEvent.tab()
      await userEvent.keyboard('Coffee')
      await userEvent.click(await screen.findByRole('option', { name: 'Create category…' }))
      await settle()
      const dialog = screen.getByRole('dialog', { name: 'Add category' })
      expect(val(within(dialog).getByLabelText('Name'))).toBe('Coffee')
      await userEvent.click(within(dialog).getByRole('button', { name: 'Add category' }))
      await settle()
      expect(screen.queryByRole('dialog')).toBeNull()
      await waitFor(() => {
        expect(val(category())).toBe('Coffee')
      })
      expect(document.activeElement).toBe(category())
    })
  })
})

import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import type { AccountDto, CommittedDto, TransactionDto } from '@/api/generated/types'
import type { MockHandlers } from '@/api/mock'
import { resetToasts } from '@/design-system/components/toast'
import { useDraftsStore } from '@/stores/drafts'
import { PREFS_KEY } from '@/stores/prefs'
import { ACCOUNTS, EUR, failWith, mountShell, settle, stubLayout } from '@/test/shell'
import { AC3_ROWS, reconcileBook, type FakeRow } from './testing'

type Book = ReturnType<typeof reconcileBook>

async function openView(book: Book, account = 'checking') {
  const mounted = await mountShell({
    path: `/accounts/${account}/reconcile`,
    handlers: book.handlers,
  })
  await settle()
  return mounted
}

const grid = () => screen.getByRole('grid')
const bodyRows = () => within(grid()).getAllByRole('row').slice(1)
const box = (name: string) => within(grid()).getByRole('checkbox', { name })
const checked = (name: string) => box(name).getAttribute('aria-checked')
const callsOf = (client: { calls: { name: string; request: unknown }[] }, name: string) =>
  client.calls.filter((c) => c.name === name).map((c) => c.request)
const summaryBar = () => screen.getByRole('region', { name: 'Reconciliation summary' })

/** Row t3 already ticked: the AC3 book balances. */
const BALANCED: FakeRow[] = AC3_ROWS.map((r) => (r.id === 't3' ? { ...r, ticked: true } : r))

describe('ReconcileView', () => {
  let restore: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    resetToasts()
    restore = stubLayout()
  })
  afterEach(() => {
    cleanup()
    restore()
  })

  it("FEAT-RECONCILE-AC3: three rows in date order, the first two ticked, Ticked '+€2,400.00 in · −€42.50 out'", async () => {
    await openView(reconcileBook())
    expect(screen.getByRole('heading', { level: 1, name: 'Reconcile Checking' })).toBeTruthy()
    expect(screen.getByText('Statement of Nov 30, 2026')).toBeTruthy()
    expect(bodyRows().map((r) => within(r).getAllByRole('gridcell')[2]?.textContent)).toEqual([
      'Salary',
      'Coffee',
      'Rent',
    ])
    expect([checked('Salary'), checked('Coffee'), checked('Rent')]).toEqual([
      'true',
      'true',
      'false',
    ])
    const bar = summaryBar()
    expect(within(bar).getByText('+€2,400.00 in · −€42.50 out')).toBeTruthy()
    expect(within(bar).getByText('Starting balance')).toBeTruthy()
    expect(within(bar).getByText('€1,407.50')).toBeTruthy()
    expect(within(bar).getByText('Difference')).toBeTruthy()
    expect(within(bar).getByText('−€950.00')).toBeTruthy()
  })

  it("FEAT-RECONCILE-AC4: ticking −950.00 flips the box at once, then shows 'Balanced' with the success icon, and enables Finish", async () => {
    const book = reconcileBook()
    let release: () => void = () => undefined
    const original = book.handlers.set_cleared as NonNullable<MockHandlers['set_cleared']>
    book.handlers.set_cleared = (r) =>
      new Promise<CommittedDto<TransactionDto[]>>((resolve) => {
        release = () => {
          resolve(original(r))
        }
      })
    const { client } = await openView(book)
    expect(screen.getByRole('button', { name: 'Finish' })).toHaveProperty('disabled', true)
    await userEvent.click(box('Rent'))
    expect(checked('Rent')).toBe('true')
    expect(within(summaryBar()).queryByText('Balanced')).toBeNull()
    expect(callsOf(client, 'set_cleared')).toEqual([
      { account: 'checking', transactions: ['t3'], cleared: true },
    ])
    release()
    await settle()
    const balanced = within(summaryBar()).getByText('Balanced')
    expect(
      balanced.closest('.reconcile-summary__difference--balanced')?.querySelector('svg'),
    ).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Finish' })).toHaveProperty('disabled', false)
    expect(checked('Rent')).toBe('true')
  })

  it("FEAT-RECONCILE-AC5: Finish opens the register with the toast 'Reconciled Checking to Nov 30, 2026.' and Undo", async () => {
    const { client, router } = await openView(reconcileBook({ rows: BALANCED }))
    await userEvent.click(screen.getByRole('button', { name: 'Finish' }))
    await settle()
    expect(callsOf(client, 'finish_reconciliation')).toEqual([
      { account: 'checking', include_later: false },
    ])
    expect(router.currentRoute.value.path).toBe('/accounts/checking')
    expect(screen.getByText('Reconciled Checking to Nov 30, 2026.')).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Undo' })).toBeTruthy()
  })

  it("FEAT-RECONCILE-AC6: an unbalanced Finish is disabled with the tooltip 'The difference must be zero to finish.'", async () => {
    await openView(reconcileBook())
    const finish = screen.getByRole('button', { name: 'Finish' })
    expect(finish).toHaveProperty('disabled', true)
    const described = document.getElementById(finish.getAttribute('aria-describedby') ?? '')
    expect(described?.textContent).toBe('The difference must be zero to finish.')
  })

  it('FEAT-RECONCILE-AC7: Finish later keeps the pending statement and opens the register', async () => {
    const { client, router } = await openView(reconcileBook())
    await userEvent.click(screen.getByRole('button', { name: 'Finish later' }))
    await settle()
    expect(router.currentRoute.value.path).toBe('/accounts/checking')
    expect(callsOf(client, 'stop_reconciliation')).toEqual([])
    expect(callsOf(client, 'finish_reconciliation')).toEqual([])
  })

  it('FEAT-RECONCILE-AC8: Stop reconciling explains, then clears and shows Undo', async () => {
    const { client, router } = await openView(reconcileBook())
    await userEvent.click(screen.getByRole('button', { name: 'More actions' }))
    await userEvent.click(await screen.findByRole('menuitem', { name: 'Stop reconciling' }))
    const dialog = await screen.findByRole('dialog', { name: 'Stop reconciling?' })
    expect(
      within(dialog).getByText(
        "Your ticks stay as 'cleared'. Only the statement details are forgotten.",
      ),
    ).toBeTruthy()
    expect(callsOf(client, 'stop_reconciliation')).toEqual([])
    await userEvent.click(within(dialog).getByRole('button', { name: 'Stop reconciling' }))
    await settle()
    expect(callsOf(client, 'stop_reconciliation')).toEqual([{ account: 'checking' }])
    expect(router.currentRoute.value.path).toBe('/accounts/checking')
    expect(screen.getByText('Stopped reconciling Checking.')).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Undo' })).toBeTruthy()
  })

  it("FEAT-RECONCILE-AC11: the toggle shows later rows below the divider 'After the statement date', and sends include_later", async () => {
    const { client } = await openView(reconcileBook())
    expect(within(grid()).queryByText('Gym')).toBeNull()
    await userEvent.click(
      screen.getByRole('switch', { name: 'Show transactions after the statement date' }),
    )
    await settle()
    const texts = bodyRows().map((r) => r.textContent)
    const divider = texts.findIndex((t) => t.includes('After the statement date'))
    expect(divider).toBe(3)
    expect(texts[4]).toContain('Gym')
    expect(callsOf(client, 'reconcile_summary').at(-1)).toEqual({
      account: 'checking',
      include_later: true,
    })
  })

  it('FEAT-RECONCILE-AC12: Space toggles the focused row, Mod+Z undoes, and Tick all with a filter sends only the matching rows in one request', async () => {
    const rows: FakeRow[] = [
      { id: 'a', amount: '-10.00', date: '2026-11-01', desc: 'Bakery north', ticked: false },
      { id: 'b', amount: '-20.00', date: '2026-11-02', desc: 'Bakery south', ticked: false },
      { id: 'c', amount: '-30.00', date: '2026-11-03', desc: 'Fuel', ticked: false },
    ]
    const { client } = await openView(
      reconcileBook({
        rows,
        over: {
          peek_undo: () => ({
            seq: 11,
            command: 'set_cleared',
            summary: { key: 'history.stop_reconciliation', params: { name: 'Checking' } },
          }),
          undo: () => ({
            value: { key: 'history.stop_reconciliation', params: { name: 'Checking' } },
            seq: 12,
          }),
        },
      }),
    )
    grid().focus()
    await userEvent.keyboard('{ArrowDown}')
    await userEvent.keyboard(' ')
    await settle()
    expect(callsOf(client, 'set_cleared')).toEqual([
      { account: 'checking', transactions: ['b'], cleared: true },
    ])
    await userEvent.keyboard('{Control>}z{/Control}')
    await settle()
    expect(client.calls.some((c) => c.name === 'undo')).toBe(true)

    await userEvent.type(
      screen.getByRole('searchbox', { name: 'Find a payee or amount' }),
      'bakery',
    )
    await settle()
    expect(bodyRows()).toHaveLength(2)
    await userEvent.click(screen.getByRole('button', { name: 'Tick all shown' }))
    await settle()
    expect(callsOf(client, 'set_cleared').at(-1)).toEqual({
      account: 'checking',
      transactions: ['a'],
      cleared: true,
    })
    expect(callsOf(client, 'set_cleared')).toHaveLength(2)
  })

  it('FEAT-RECONCILE-AC14: a USD account shows its amounts and the difference with the USD marker', async () => {
    const USD = 'c-usd'
    const statement = { date: '2026-11-30', ending_balance: '100.00' }
    const accounts: AccountDto[] = [
      ...ACCOUNTS,
      {
        ...(ACCOUNTS[0] as AccountDto),
        id: 'savings-us',
        name: 'Savings US',
        commodity: USD,
        pending_statement: statement,
      },
    ]
    const book = reconcileBook({
      account: 'savings-us',
      commodity: USD,
      accounts,
      statement,
      rows: [{ id: 'u1', amount: '-12.50', date: '2026-11-05', desc: 'Fee', ticked: false }],
      over: {
        list_commodities: () => ({
          total: 2,
          offset: 0,
          rows: [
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
          ],
        }),
      },
    })
    await openView(book, 'savings-us')
    expect(within(grid()).getByRole('columnheader', { name: 'Amount (USD)' })).toBeTruthy()
    const bar = summaryBar()
    expect(within(bar).getAllByText(/USD\s100\.00/)).toHaveLength(2)
    expect(within(bar).getAllByText(/USD/).length).toBeGreaterThanOrEqual(3)
    expect(within(bar).queryByText(/€/)).toBeNull()
  })

  it('FEAT-RECONCILE-AC16: Mod+Enter finishes when balanced, and does nothing otherwise', async () => {
    const unbalanced = await openView(reconcileBook())
    await userEvent.keyboard('{Control>}{Enter}{/Control}')
    await settle()
    expect(callsOf(unbalanced.client, 'finish_reconciliation')).toEqual([])
    cleanup()

    const balanced = await openView(reconcileBook({ rows: BALANCED }))
    await userEvent.keyboard('{Control>}{Enter}{/Control}')
    await settle()
    expect(callsOf(balanced.client, 'finish_reconciliation')).toEqual([
      { account: 'checking', include_later: false },
    ])
  })

  it('Space in the filter field types a space and ticks nothing', async () => {
    const { client } = await openView(reconcileBook())
    const field = screen.getByRole('searchbox', { name: 'Find a payee or amount' })
    await userEvent.type(field, 'a b')
    await settle()
    expect((field as HTMLInputElement).value).toBe('a b')
    expect(callsOf(client, 'set_cleared')).toEqual([])
  })

  it("the empty list shows 'Nothing to reconcile up to this date…' with Add transaction", async () => {
    await openView(reconcileBook({ rows: [] }))
    expect(screen.getByText('Nothing to reconcile up to this date.')).toBeTruthy()
    expect(
      screen.getByText("If the difference isn't zero, add the missing transactions."),
    ).toBeTruthy()
    expect(screen.getAllByRole('button', { name: 'Add transaction' }).length).toBeGreaterThan(0)
  })

  it('expert mode shows Debit and Credit columns', async () => {
    localStorage.setItem(PREFS_KEY, JSON.stringify({ expert: true }))
    await openView(reconcileBook())
    const headers = within(grid())
      .getAllByRole('columnheader')
      .map((h) => h.textContent.trim())
    expect(headers).toContain('Debit')
    expect(headers).toContain('Credit')
    expect(headers.some((h) => h.startsWith('Amount'))).toBe(false)
  })

  it('FEAT-RECONCILE: a reconciliation finished elsewhere returns to the register with one toast', async () => {
    const book = reconcileBook({
      over: {
        reconcile_summary: failWith('reconcile.no_pending'),
        reconcile_page: failWith('reconcile.no_pending'),
      },
    })
    const { router } = await openView(book)
    await settle()
    expect(router.currentRoute.value.path).toBe('/accounts/checking')
    const toasts = [...document.querySelectorAll('.k-toast')].map((e) => e.textContent)
    expect(toasts).toHaveLength(1)
    expect(toasts[0]).toMatch(/finished or stopped, perhaps on another device/)
  })

  it('a failed list shows Try again', async () => {
    await openView(reconcileBook({ over: { reconcile_page: failWith('storage.io') } }))
    expect(screen.getByRole('button', { name: 'Try again' })).toBeTruthy()
  })

  it('without a pending statement the view opens the statement dialog, and Cancel goes back to the register (decision 11)', async () => {
    const book = reconcileBook({ accounts: ACCOUNTS })
    const { router } = await openView(book)
    const dialog = screen.getByRole('dialog', { name: 'Reconcile Checking' })
    await userEvent.click(within(dialog).getByRole('button', { name: 'Cancel' }))
    await settle()
    expect(router.currentRoute.value.path).toBe('/accounts/checking')
  })

  it('an account that cannot be reconciled goes to its register (decision 11)', async () => {
    const { router, client } = await openView(reconcileBook(), 'salary')
    expect(router.currentRoute.value.path).toBe('/accounts/salary')
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(callsOf(client, 'reconcile_summary')).toEqual([])
  })

  it('FEAT-RECONCILE 4.5: a click on the row ticks it, like its box', async () => {
    const { client } = await openView(reconcileBook())
    const rent = bodyRows()[2] as HTMLElement
    await userEvent.click(within(rent).getAllByRole('gridcell')[1] as HTMLElement)
    await settle()
    expect(callsOf(client, 'set_cleared')).toEqual([
      { account: 'checking', transactions: ['t3'], cleared: true },
    ])
  })

  it('FEAT-RECONCILE-AC9: a transaction saved from the entry row is sent with cleared: true, and appears ticked and counted', async () => {
    // The entry is dated today: a statement dated later lists it.
    const book = reconcileBook({ statement: { date: '2099-12-31', ending_balance: '1407.50' } })
    const { client } = await openView(book)
    expect(screen.queryByRole('group', { name: 'New transaction' })).toBeNull()
    await userEvent.click(screen.getByRole('button', { name: 'Add transaction' }))
    await settle()
    const row = screen.getByRole('group', { name: 'New transaction' })
    expect(document.activeElement).toBe(within(row).getByRole('combobox', { name: 'Description' }))
    await userEvent.keyboard('Bank fee')
    await userEvent.tab()
    await userEvent.keyboard('Groceries')
    await userEvent.tab()
    await userEvent.keyboard('4.20{Enter}')
    await settle()
    const saves = callsOf(client, 'save_entry') as { cleared: boolean; form: { account: string } }[]
    expect(saves.map((r) => [r.cleared, r.form.account])).toEqual([[true, 'checking']])
    expect(checked('Bank fee')).toBe('true')
    expect(within(summaryBar()).getByText('+€2,400.00 in · −€46.70 out')).toBeTruthy()
  })

  it('Esc in the entry row closes it without saving', async () => {
    const { client } = await openView(reconcileBook())
    await userEvent.click(screen.getByRole('button', { name: 'Add transaction' }))
    await settle()
    await userEvent.keyboard('Half typed')
    await userEvent.keyboard('{Escape}')
    await settle()
    // The first Esc may close a suggestion list; the row closes once its text is discarded.
    if (screen.queryByRole('group', { name: 'New transaction' })) {
      await userEvent.keyboard('{Escape}')
      await settle()
    }
    expect(screen.queryByRole('group', { name: 'New transaction' })).toBeNull()
    expect(callsOf(client, 'save_entry')).toEqual([])
  })

  it('N opens the entry row', async () => {
    await openView(reconcileBook())
    ;(document.activeElement as HTMLElement | null)?.blur()
    await userEvent.keyboard('n')
    await settle()
    expect(screen.getByRole('group', { name: 'New transaction' })).toBeTruthy()
  })

  it('Enter on a focused row opens the edit row in place; saving refetches the list and the summary', async () => {
    const { client } = await openView(reconcileBook())
    grid().focus()
    await userEvent.keyboard('{ArrowDown}{ArrowDown}{Enter}')
    await settle()
    const edit = screen.getByRole('group', { name: 'Edit transaction' })
    expect(grid().contains(edit)).toBe(true)
    const description = within(edit).getByRole('combobox', { name: 'Description' })
    expect((description as HTMLInputElement).value).toBe('Rent')
    const summaries = callsOf(client, 'reconcile_summary').length
    await userEvent.clear(description)
    await userEvent.type(description, 'Rent December{Enter}')
    await settle()
    const saves = callsOf(client, 'save_entry') as { form: { transaction: string | null } }[]
    expect(saves.map((r) => r.form.transaction)).toEqual(['t3'])
    expect(screen.queryByRole('group', { name: 'Edit transaction' })).toBeNull()
    expect(bodyRows().map((r) => within(r).getAllByRole('gridcell')[2]?.textContent)).toContain(
      'Rent December',
    )
    expect(callsOf(client, 'reconcile_summary').length).toBeGreaterThan(summaries)
  })

  it("a half-typed entry is kept as a draft of the view's path and shown again on return (UX-APP-SHELL 4.6)", async () => {
    const { router } = await openView(reconcileBook())
    await userEvent.click(screen.getByRole('button', { name: 'Add transaction' }))
    await settle()
    await userEvent.keyboard('Half typed')
    await router.push('/accounts/checking')
    await settle()
    expect(useDraftsStore().get('/accounts/checking/reconcile?entry=new')).toBeTruthy()
    await router.push('/accounts/checking/reconcile')
    await settle()
    const row = screen.getByRole('group', { name: 'New transaction' })
    const description = within(row).getByRole('combobox', { name: 'Description' })
    expect((description as HTMLInputElement).value).toBe('Half typed')
  })

  it('FEAT-RECONCILE-AC16: Space on a just-focused list ticks its first row, where the active cell is', async () => {
    const { client } = await openView(reconcileBook())
    grid().focus()
    await userEvent.keyboard(' ')
    await settle()
    expect(callsOf(client, 'set_cleared')).toEqual([
      { account: 'checking', transactions: ['t1'], cleared: false },
    ])
  })

  it('Finish waits for a tick on its way: neither the button nor Mod+Enter finishes before the core confirms (final review)', async () => {
    const book = reconcileBook({ rows: BALANCED })
    let release: () => void = () => undefined
    const original = book.handlers.set_cleared as NonNullable<MockHandlers['set_cleared']>
    book.handlers.set_cleared = (r) =>
      new Promise<CommittedDto<TransactionDto[]>>((resolve) => {
        release = () => {
          resolve(original(r))
        }
      })
    const { client } = await openView(book)
    expect(screen.getByRole('button', { name: 'Finish' })).toHaveProperty('disabled', false)
    await userEvent.click(box('Rent'))
    expect(checked('Rent')).toBe('false')
    expect(screen.getByRole('button', { name: 'Finish' })).toHaveProperty('disabled', true)
    ;(document.activeElement as HTMLElement | null)?.blur()
    await userEvent.keyboard('{Control>}{Enter}{/Control}')
    await settle()
    expect(callsOf(client, 'finish_reconciliation')).toEqual([])
    release()
    await settle()
    // Unticked, the statement no longer balances.
    expect(screen.getByRole('button', { name: 'Finish' })).toHaveProperty('disabled', true)
    expect(callsOf(client, 'finish_reconciliation')).toEqual([])
  })

  it('Review Focus 2: a tick after another tab finished refetches, and the view returns to the register with one toast (final review)', async () => {
    let finishedElsewhere = false
    const book = reconcileBook()
    const summary = book.handlers.reconcile_summary as NonNullable<
      MockHandlers['reconcile_summary']
    >
    const page = book.handlers.reconcile_page as NonNullable<MockHandlers['reconcile_page']>
    const gone = failWith('reconcile.no_pending')
    book.handlers.reconcile_summary = (r) => (finishedElsewhere ? gone() : summary(r))
    book.handlers.reconcile_page = (r) => (finishedElsewhere ? gone() : page(r))
    book.handlers.set_cleared = failWith('transaction.reconciled_not_toggled')
    const { router } = await openView(book)
    // Tab A finishes: Salary is Reconciled now, so B's untick is refused.
    finishedElsewhere = true
    await userEvent.click(box('Salary'))
    await settle()
    expect(router.currentRoute.value.path).toBe('/accounts/checking')
    const toasts = [...document.querySelectorAll('.k-toast')].map((e) => e.textContent)
    expect(toasts).toHaveLength(1)
    expect(toasts[0]).toMatch(/finished or stopped, perhaps on another device/)
  })

  it("Esc in the edit row discards with 'Changes discarded' and Undo, which brings the edit back (FEAT-REGISTER-AC18, final review)", async () => {
    const { client } = await openView(reconcileBook())
    grid().focus()
    await userEvent.keyboard('{ArrowDown}{ArrowDown}{Enter}')
    await settle()
    const edit = screen.getByRole('group', { name: 'Edit transaction' })
    const description = within(edit).getByRole('combobox', { name: 'Description' })
    await userEvent.clear(description)
    await userEvent.type(description, 'Rent typo')
    await userEvent.keyboard('{Escape}')
    await settle()
    if (screen.queryByRole('group', { name: 'Edit transaction' })) {
      await userEvent.keyboard('{Escape}')
      await settle()
    }
    expect(screen.queryByRole('group', { name: 'Edit transaction' })).toBeNull()
    expect(callsOf(client, 'save_entry')).toEqual([])
    expect(screen.getByText('Changes discarded')).toBeTruthy()
    await userEvent.click(screen.getByRole('button', { name: 'Undo' }))
    await settle()
    const back = screen.getByRole('group', { name: 'Edit transaction' })
    expect(
      within(back).getByRole<HTMLInputElement>('combobox', { name: 'Description' }).value,
    ).toBe('Rent typo')
  })

  it('an adjustment whose difference changed meanwhile refetches the summary (final review)', async () => {
    const statement = { date: '2026-11-30', ending_balance: '1411.70' }
    const groceries = ACCOUNTS.find((a) => a.id === 'groceries') as AccountDto
    const book = reconcileBook({
      statement,
      accounts: [
        ...ACCOUNTS.map((a) => (a.id === 'checking' ? { ...a, pending_statement: statement } : a)),
        { ...groceries, id: 'fees', name: 'Bank fees' },
      ],
      rows: AC3_ROWS.map((r) => ({ ...r, ticked: true })),
      over: {
        account_targets: (r) => (r.purpose === 'reconcile_adjustment' ? ['groceries', 'fees'] : []),
        add_reconcile_adjustment: failWith('reconcile.difference_changed'),
      },
    })
    const { client } = await openView(book)
    await userEvent.click(screen.getByRole('button', { name: 'Add an adjustment…' }))
    await settle()
    const dialog = screen.getByRole('dialog', { name: 'Add an adjustment' })
    await userEvent.click(within(dialog).getByRole('combobox', { name: 'Category' }))
    await settle()
    await userEvent.click(screen.getByRole('option', { name: 'Bank fees' }))
    const summaries = client.calls.filter((c) => c.name === 'reconcile_summary').length
    await userEvent.click(within(dialog).getByRole('button', { name: 'Book the difference' }))
    await settle()
    expect(client.calls.filter((c) => c.name === 'reconcile_summary').length).toBeGreaterThan(
      summaries,
    )
  })
})

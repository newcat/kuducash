import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { AccountDto, CommodityDto } from '@/api/generated/types'
import type { MockHandlers } from '@/api/mock'
import { useCommandRegistry } from '@/commands/registry'
import { resetToasts } from '@/design-system/components/toast'
import { usePrefsStore } from '@/stores/prefs'
import { ACCOUNTS, failWith, openBookHandlers } from '@/test/book'
import { settle, stubLayout } from '@/test/dom'
import { mountComponent } from '@/test/mount'
import { expectNoForbiddenTerm } from '@/test/terms'
import AccountDialogHost from './AccountDialogHost.vue'
import { useConnectionStore } from '@/stores/connection'
import { useAccountDialogs } from './dialogs'
import * as SECURITY from '../securities/testing'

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
const VWCE: CommodityDto = {
  id: 'c-vwce',
  namespace: 'XETRA',
  symbol: 'VWCE',
  name: 'Vanguard FTSE All-World',
  scale: 4,
  is_currency: false,
  isin: null,
  price_provider: null,
  provider_params: [],
}

const committed = <T>(value: T) => ({ value, seq: 1 })

function created(over: Partial<AccountDto>): AccountDto {
  return {
    id: 'new-1',
    name: 'Checking 2',
    class: 'asset',
    kind: 'bank',
    commodity: 'c-eur',
    parent: null,
    placeholder: false,
    hidden: false,
    code: null,
    description: null,
    notes: null,
    last_statement: null,
    pending_statement: null,
    statement_ref: null,
    csv_layout_saved: false,
    forget_csv_layout: false,
    ...over,
  }
}

/** The dialogs' host alone: it renders the open dialog and registers the account commands. */
async function open(over: MockHandlers = {}, path = '/overview') {
  const mounted = await mountComponent(AccountDialogHost, {
    path,
    handlers: openBookHandlers({
      list_commodities: () => ({ total: 2, offset: 0, rows: [EUR, VWCE] }),
      account_name_free: () => true,
      account_usage: () => ({ transactions: 0, children: 0, balances: [] }),
      account_targets: () => [],
      ...over,
    }),
  })
  return mounted
}

const dialog = () => screen.getByRole('dialog')
const val = (el: Element) => (el as HTMLInputElement).value
const field = (name: string | RegExp) => within(dialog()).getByLabelText(name)

async function choose(
  label: string | RegExp,
  option: string | RegExp,
  search?: string,
): Promise<void> {
  const box = within(dialog()).getByRole('combobox', { name: label })
  await userEvent.click(box)
  await settle()
  // Long lists (the ISO currencies) are virtualised: typing narrows them first.
  if (search !== undefined) {
    await userEvent.clear(box)
    await userEvent.type(box, search)
    await settle()
  }
  await userEvent.click(screen.getByRole('option', { name: option }))
  await settle()
}

/** The date field is segmented; pasting ISO text sets it (NFR-I18N 5.4). */
function pasteDate(root: HTMLElement, text: string): void {
  const paste = new Event('paste', { bubbles: true, cancelable: true }) as Event & {
    clipboardData: { getData: () => string }
  }
  paste.clipboardData = { getData: () => text }
  root.querySelector('[data-reka-date-field-segment="day"]')?.dispatchEvent(paste)
}

async function runCommand(id: string): Promise<void> {
  await useCommandRegistry().byId(id)?.run()
  await settle()
}

describe('Add / Edit account dialog', () => {
  let restore: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    restore = stubLayout()
  })
  afterEach(() => {
    cleanup()
    resetToasts()
    restore()
    vi.useRealTimers()
  })

  it('FEAT-ACCOUNTS-AC1: plain Type lists the eleven types in order and no label has a forbidden term', async () => {
    await open()
    await runCommand('account.new')
    expect(within(dialog()).getByRole('heading', { name: 'Add account' })).toBeTruthy()
    expectNoForbiddenTerm(dialog().textContent)
    await userEvent.click(within(dialog()).getByRole('combobox', { name: 'Type' }))
    await settle()
    expect(screen.getAllByRole('option').map((o) => o.textContent.trim())).toEqual([
      'Bank account',
      'Cash',
      'Investment',
      'Money owed to me',
      'Other asset',
      'Credit card',
      'Loan',
      'Money I owe',
      'Other debt',
      'Spending category',
      'Income category',
    ])
    // The list opens outside the dialog's element.
    expectNoForbiddenTerm(screen.getByRole('listbox').textContent)
  })

  it('FEAT-ACCOUNTS-AC2: Checking 2 with 1,250.00 Money in as of 2026-11-01 is one create_account, then its view opens', async () => {
    const { client, router } = await open({
      create_account: () => committed(created({})),
    })
    await runCommand('account.new')
    await userEvent.type(field('Name'), 'Checking 2')
    await userEvent.type(field('Starting balance'), '1,250.00')
    pasteDate(dialog(), '2026-11-01')
    await settle()
    await userEvent.click(within(dialog()).getByRole('button', { name: 'Add account' }))
    await settle()
    const calls = client.calls.filter((c) => c.name === 'create_account')
    expect(calls).toHaveLength(1)
    expect(calls[0]?.request).toEqual({
      draft: {
        name: 'Checking 2',
        class: 'asset',
        kind: 'bank',
        commodity: { kind: 'existing', id: 'c-eur' },
        parent: null,
        placeholder: false,
        hidden: false,
        code: null,
        description: null,
        notes: null,
        statement_ref: null,
      },
      starting_balance: {
        amount: '1250.00',
        as_of: '2026-11-01',
        labels: { account_name: 'Starting balances', description: 'Starting balance' },
      },
    })
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(router.currentRoute.value.fullPath).toBe('/accounts/new-1')
  })

  it("FEAT-ACCOUNTS 2.4: opened for the entry, creating returns the id and doesn't navigate", async () => {
    const { router } = await open(
      {
        create_account: () =>
          committed(created({ id: 'new-cat', name: 'Coffee', class: 'expense', kind: 'category' })),
      },
      '/accounts/checking',
    )
    await settle()
    const result = useAccountDialogs().openAddForEntry({ category: true, name: 'Coffee' })
    await settle()
    expect(val(field('Name'))).toBe('Coffee')
    await userEvent.click(within(dialog()).getByRole('button', { name: 'Add category' }))
    await settle()
    expect(await result).toBe('new-cat')
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(router.currentRoute.value.fullPath).toBe('/accounts/checking')
  })

  it('FEAT-ACCOUNTS 2.4: opened for the entry, cancelling returns null', async () => {
    await open({}, '/accounts/checking')
    await settle()
    const result = useAccountDialogs().openAddForEntry({ category: true, name: 'Coffee' })
    await settle()
    await userEvent.click(within(dialog()).getByRole('button', { name: 'Cancel' }))
    await settle()
    expect(await result).toBeNull()
  })

  it('FEAT-ACCOUNTS 4.1: a typed -200 picks Money out and keeps 200, stored as -200.00', async () => {
    const { client } = await open({
      create_account: () => committed(created({})),
    })
    await runCommand('account.new')
    await userEvent.type(field('Name'), 'Overdrawn')
    await userEvent.type(field('Starting balance'), '-200')
    await userEvent.tab()
    await settle()
    expect((field('Starting balance') as HTMLInputElement).value).toBe('200.00')
    expect(within(dialog()).getByRole('combobox', { name: 'Direction' }).textContent).toContain(
      'Money out',
    )
    await userEvent.click(within(dialog()).getByRole('button', { name: 'Add account' }))
    await settle()
    const call = client.calls.find((c) => c.name === 'create_account')
    expect(
      (call?.request as { starting_balance: { amount: string } }).starting_balance.amount,
    ).toBe('-200.00')
  })

  it('FEAT-ACCOUNTS-AC5: Bank account after Inside: Food resets Inside with an inline hint', async () => {
    await open()
    useAccountDialogs().openAdd({ parent: 'food' })
    await settle()
    expect((field('Inside') as HTMLInputElement).value).toBe('Food')
    expect(within(dialog()).queryByRole('combobox', { name: 'Starting balance' })).toBeNull()
    await choose('Type', 'Bank account')
    expect((field('Inside') as HTMLInputElement).value).toBe('Top level')
    expect(dialog().textContent).toContain(
      "'Inside' is back to Top level, because Food holds a different type.",
    )
  })

  it('FEAT-ACCOUNTS-AC6: with transactions, Currency and Group are disabled and explained; Bank → Cash saves', async () => {
    const checking = ACCOUNTS.find((a) => a.id === 'checking')!
    const { client } = await open({
      account_usage: () => ({ transactions: 12, children: 0, balances: [] }),
      update_account: (r) => committed(r.account),
    })
    useAccountDialogs().openEdit('checking')
    await settle()
    expect(within(dialog()).getByRole('heading', { name: 'Edit account' })).toBeTruthy()
    expect(field('Currency').hasAttribute('disabled')).toBe(true)
    expect(dialog().textContent).toContain(
      "The currency can't change because this account has transactions.",
    )
    expect(
      within(dialog())
        .getByRole('checkbox', { name: 'Use only to group other accounts' })
        .hasAttribute('disabled'),
    ).toBe(true)
    expect(dialog().textContent).toContain("Accounts with transactions can't be groups.")
    expect(within(dialog()).queryByLabelText('Starting balance')).toBeNull()
    await choose('Type', 'Cash')
    await userEvent.click(within(dialog()).getByRole('button', { name: 'Save' }))
    await settle()
    const update = client.calls.find((c) => c.name === 'update_account')
    expect(update?.request).toEqual({ account: { ...checking, kind: 'cash' } })
    expect(screen.queryByRole('dialog')).toBeNull()
  })

  it('FEAT-ACCOUNTS-AC22: expert mode shows Class and Kind, offers Equity/other, never opening_balance', async () => {
    const { client } = await open({
      create_account: (r) => committed(created({ ...r.draft, kind: 'other', commodity: 'c-eur' })),
    })
    usePrefsStore().set('expert', true)
    await runCommand('account.new')
    expect(within(dialog()).queryByRole('combobox', { name: 'Type' })).toBeNull()
    await choose('Class', 'Equity')
    await userEvent.click(within(dialog()).getByRole('combobox', { name: 'Kind' }))
    await settle()
    expect(screen.getAllByRole('option').map((o) => o.textContent.trim())).toEqual(['Other'])
    await userEvent.keyboard('{Escape}')
    await settle()
    await userEvent.type(field('Name'), 'Adjustments 2')
    await userEvent.click(within(dialog()).getByRole('button', { name: 'Add account' }))
    await settle()
    const call = client.calls.find((c) => c.name === 'create_account')
    expect(call?.request).toMatchObject({
      draft: { class: 'equity', kind: 'other' },
      starting_balance: null,
    })
  })

  it('FEAT-IMPORT-BANK-AC22: expert mode shows the statement account number, which can be set and cleared; plain mode hides it', async () => {
    const checking = { ...ACCOUNTS.find((a) => a.id === 'checking')!, statement_ref: 'DE02 1203' }
    const { client } = await open({
      account_usage: () => ({ transactions: 0, children: 0, balances: [] }),
      list_accounts: () => ({
        total: ACCOUNTS.length,
        offset: 0,
        rows: ACCOUNTS.map((a) => (a.id === 'checking' ? checking : a)),
      }),
      update_account: (r) => committed(r.account),
    })
    useAccountDialogs().openEdit('checking')
    await settle()
    expect(within(dialog()).queryByLabelText('Statement account number')).toBeNull()
    await userEvent.click(within(dialog()).getByRole('button', { name: 'Cancel' }))
    await settle()
    usePrefsStore().set('expert', true)
    useAccountDialogs().openEdit('checking')
    await settle()
    const input = field('Statement account number')
    expect(val(input)).toBe('DE02 1203')
    await userEvent.clear(input)
    await userEvent.click(within(dialog()).getByRole('button', { name: 'Save' }))
    await settle()
    const update = client.calls.find((c) => c.name === 'update_account')
    expect(update?.request).toMatchObject({ account: { id: 'checking', statement_ref: null } })
  })

  it('FEAT-IMPORT-CSV-AC22: forget layout: expert mode shows the saved layout, Forget layout and Save send forget_csv_layout; plain mode and accounts without one show nothing', async () => {
    const withLayout = { ...ACCOUNTS.find((a) => a.id === 'checking')!, csv_layout_saved: true }
    const handlers: MockHandlers = {
      account_usage: () => ({ transactions: 0, children: 0, balances: [] }),
      list_accounts: () => ({
        total: ACCOUNTS.length,
        offset: 0,
        rows: ACCOUNTS.map((a) => (a.id === 'checking' ? withLayout : a)),
      }),
      update_account: (r) => committed(r.account),
    }
    const { client } = await open(handlers)
    // Plain mode: nothing.
    useAccountDialogs().openEdit('checking')
    await settle()
    expect(within(dialog()).queryByText('CSV layout')).toBeNull()
    expect(within(dialog()).queryByRole('button', { name: 'Forget layout' })).toBeNull()
    await userEvent.click(within(dialog()).getByRole('button', { name: 'Cancel' }))
    await settle()
    // Expert mode: the row, and no row for an account without a layout.
    usePrefsStore().set('expert', true)
    useAccountDialogs().openEdit('checking')
    await settle()
    expect(within(dialog()).getByText('CSV layout')).toBeTruthy()
    expect(within(dialog()).getByText('Saved')).toBeTruthy()
    await userEvent.click(within(dialog()).getByRole('button', { name: 'Forget layout' }))
    expect(within(dialog()).queryByRole('button', { name: 'Forget layout' })).toBeNull()
    await userEvent.click(within(dialog()).getByRole('button', { name: 'Save' }))
    await settle()
    const update = client.calls.find((c) => c.name === 'update_account')
    expect(update?.request).toMatchObject({
      account: { id: 'checking', forget_csv_layout: true },
    })
    useAccountDialogs().openEdit('groceries')
    await settle()
    expect(within(dialog()).queryByText('CSV layout')).toBeNull()
  })

  it('without Forget layout, Save does not touch the saved layout', async () => {
    const withLayout = { ...ACCOUNTS.find((a) => a.id === 'checking')!, csv_layout_saved: true }
    const { client } = await open({
      account_usage: () => ({ transactions: 0, children: 0, balances: [] }),
      list_accounts: () => ({
        total: ACCOUNTS.length,
        offset: 0,
        rows: ACCOUNTS.map((a) => (a.id === 'checking' ? withLayout : a)),
      }),
      update_account: (r) => committed(r.account),
    })
    useAccountDialogs().openEdit('checking')
    await settle()
    await userEvent.click(within(dialog()).getByRole('button', { name: 'Save' }))
    await settle()
    const update = client.calls.find((c) => c.name === 'update_account')
    expect(update?.request).toMatchObject({ account: { forget_csv_layout: false } })
  })

  it('duplicate name hint from account_name_free after the debounce, one call per pause', async () => {
    const { client } = await open({ account_name_free: (r) => r.name.toLowerCase() !== 'savings' })
    await runCommand('account.new')
    // Typing in one go is one pause (src/test/debounce.ts); settle ends it.
    await userEvent.type(field('Name'), 'Savings')
    await settle()
    const checks = client.calls.filter((c) => c.name === 'account_name_free')
    expect(checks).toHaveLength(1)
    expect(checks[0]?.request).toEqual({ parent: null, name: 'Savings', except: null })
    expect(dialog().textContent).toContain("There's already an account called 'Savings' here.")
  })

  // When it's offered is showsStartingBalance's rule (account-form.test.ts); this checks the
  // dialog follows it. Editing shows none either (AC6).
  it('the starting balance field is shown for a new account, not for a new category', async () => {
    await open()
    await runCommand('account.new')
    expect(within(dialog()).queryByLabelText('Starting balance')).not.toBeNull()
    await runCommand('account.newCategory')
    expect(within(dialog()).getByRole('heading', { name: 'Add category' })).toBeTruthy()
    expect(within(dialog()).queryByLabelText('Starting balance')).toBeNull()
  })

  it('plain mode keeps Account number, Description and Notes behind More', async () => {
    await open()
    await runCommand('account.new')
    expect(within(dialog()).queryByLabelText('Account number')).toBeNull()
    const more = within(dialog()).getByRole('button', { name: 'More' })
    expect(more.getAttribute('aria-expanded')).toBe('false')
    await userEvent.click(more)
    expect(more.getAttribute('aria-expanded')).toBe('true')
    expect(within(dialog()).getByLabelText('Account number')).toBeTruthy()
    expect(within(dialog()).getByLabelText('Description')).toBeTruthy()
    expect(within(dialog()).getByLabelText('Notes')).toBeTruthy()
  })

  it('Enter submits once while pending', async () => {
    let release: () => void = () => undefined
    const { client } = await open({
      create_account: () =>
        new Promise((resolve) => {
          release = () => {
            resolve(committed(created({})))
          }
        }),
    })
    await runCommand('account.new')
    await userEvent.type(field('Name'), 'Checking 2{Enter}{Enter}')
    await settle()
    expect(client.calls.filter((c) => c.name === 'create_account')).toHaveLength(1)
    release()
    await settle()
  })

  it('server error account.duplicate_name shows inline on Name', async () => {
    await open({ create_account: failWith('account.duplicate_name') })
    await runCommand('account.new')
    await userEvent.type(field('Name'), 'Checking{Enter}')
    await settle()
    const name = field('Name')
    expect(name.getAttribute('aria-invalid')).toBe('true')
    expect(dialog().textContent).toContain(
      'Another account in the same place already has this name. Choose a different name.',
    )
    expect(screen.getByRole('dialog')).toBeTruthy()
  })

  const HINT =
    'For a fund or stock, choose the security itself. Each security needs its own account.'
  const addSecurity = () => within(dialog()).queryByRole('button', { name: 'Add security…' })

  it('FEAT-COMMODITIES-AC3: plain Investment offers Add security… with a hint, Bank account neither', async () => {
    await open()
    await runCommand('account.new')
    expect(addSecurity()).toBeNull()
    expect(within(dialog()).queryByText(HINT)).toBeNull()
    await choose('Type', 'Investment')
    expect(addSecurity()).toBeTruthy()
    expect(within(dialog()).getByText(HINT)).toBeTruthy()
  })

  it('FEAT-COMMODITIES 4.5: a read-only book disables Add security…', async () => {
    await open()
    await runCommand('account.new')
    await choose('Type', 'Investment')
    useConnectionStore().rewriting = true
    await settle()
    expect((addSecurity() as HTMLButtonElement).disabled).toBe(true)
  })

  it('FEAT-COMMODITIES-AC11: the security added from the dialog is its currency, without an account section', async () => {
    const ACME: CommodityDto = { ...VWCE, id: 'c-acme', symbol: 'ACME', name: 'Acme Corp' }
    let commodities = [EUR, VWCE]
    const { client } = await open({
      list_commodities: () => ({ total: commodities.length, offset: 0, rows: commodities }),
      create_security: () => {
        commodities = [...commodities, ACME]
        return committed({ security: ACME, account: null })
      },
    })
    await runCommand('account.new')
    await userEvent.type(field('Name'), 'My Acme')
    await choose('Type', 'Investment')
    await userEvent.click(addSecurity() as HTMLElement)
    await settle()
    const security = screen.getByRole('dialog', { name: 'Add security' })
    expect(within(security).queryByLabelText('Create an account to track what you own')).toBeNull()
    await userEvent.type(within(security).getByLabelText('Name'), 'Acme Corp')
    await userEvent.type(within(security).getByLabelText('Symbol'), 'ACME')
    await userEvent.click(within(security).getByRole('button', { name: 'Add security' }))
    await settle()
    expect(client.calls.find((c) => c.name === 'create_security')?.request).toMatchObject({
      account: null,
    })
    expect(screen.queryByRole('dialog', { name: 'Add security' })).toBeNull()
    expect(val(field('Currency'))).toContain('ACME')
    expect(val(field('Name'))).toBe('My Acme')
    expect(document.activeElement).toBe(addSecurity())
    // A parent chosen afterwards doesn't take the security away.
    await choose('Inside', 'Checking')
    expect(val(field('Currency'))).toContain('ACME')
  })

  it('FEAT-COMMODITIES 3.4: opened for a security, it is Investment in it, inside the broker', async () => {
    await open({
      list_accounts: () => ({
        total: SECURITY.SECURITY_ACCOUNTS.length,
        offset: 0,
        rows: SECURITY.SECURITY_ACCOUNTS,
      }),
    })
    useAccountDialogs().openAdd({ security: VWCE.id })
    await settle()
    expect(field('Type').textContent).toContain('Investment')
    expect(val(field('Currency'))).toContain('VWCE')
    expect(val(field('Inside'))).toBe('My broker')
  })
})

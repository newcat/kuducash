import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import type { AccountDto, AccountUsageDto } from '@/api/generated/types'
import type { MockHandlers } from '@/api/mock'
import { resetToasts, useToast } from '@/design-system/components/toast'
import { ACCOUNTS, failWith, openBookHandlers } from '@/test/book'
import { settle, stubLayout } from '@/test/dom'
import { mountComponent } from '@/test/mount'
import AccountDialogHost from './AccountDialogHost.vue'
import { useAccountDialogs } from './dialogs'

const groceries = ACCOUNTS.find((a) => a.id === 'groceries') as AccountDto
const cat = (id: string, name: string, parent: string | null = null): AccountDto => ({
  ...groceries,
  id,
  name,
  parent,
})
const BOOK: AccountDto[] = [
  ...ACCOUNTS,
  cat('restaurants', 'Restaurants'),
  cat('eating', 'Eating out'),
  cat('lunch', 'Lunch', 'restaurants'),
  cat('dinner', 'Dinner', 'restaurants'),
  cat('snacks', 'Snacks', 'restaurants'),
]

async function open(
  opts: { usage?: AccountUsageDto; merge?: boolean; path?: string; over?: MockHandlers } = {},
) {
  const mounted = await mountComponent(AccountDialogHost, {
    path: opts.path ?? '/overview',
    handlers: openBookHandlers({
      list_accounts: (r) => ({ total: BOOK.length, offset: r.offset, rows: BOOK }),
      account_usage: () => opts.usage ?? { transactions: 214, children: 3, balances: [] },
      account_targets: (r) =>
        r.purpose === 'transactions' ? ['eating', 'groceries', 'opening'] : ['food', 'eating'],
      delete_account_moving: () => ({ value: null, seq: 1 }),
      ...opts.over,
    }),
  })
  useAccountDialogs().openDelete('restaurants', { merge: opts.merge ?? false })
  await settle()
  return mounted
}

const dialog = () => screen.getByRole('dialog')
const lastToast = () => useToast().toasts.value.at(-1)

async function pick(label: string, option: string): Promise<void> {
  await userEvent.click(within(dialog()).getByRole('combobox', { name: label }))
  await settle()
  await userEvent.click(screen.getByRole('option', { name: option }))
  await settle()
}

const TX = 'Move its 214 transactions to:'
const SUB = 'Move its 3 sub-accounts to:'

describe('Delete account… and Merge into…', () => {
  let restore: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    restore = stubLayout()
  })
  afterEach(() => {
    cleanup()
    resetToasts()
    restore()
  })

  it('FEAT-ACCOUNTS-AC17: merging Restaurants into Eating out is one delete_account_moving, with Undo', async () => {
    const { client } = await open({
      merge: true,
      usage: { transactions: 214, children: 0, balances: [] },
    })
    expect(dialog().textContent).toContain(
      'Move all transactions into another account and remove this one.',
    )
    await pick(TX, 'Eating out')
    await userEvent.click(within(dialog()).getByRole('button', { name: 'Move and delete' }))
    await settle()
    const calls = client.calls.filter((c) => c.name === 'delete_account_moving')
    expect(calls.map((c) => c.request)).toEqual([
      { id: 'restaurants', transactions_to: 'eating', children_to: null },
    ])
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(lastToast()?.text).toBe("Deleted 'Restaurants'")
    expect(lastToast()?.action?.label).toBe('Undo')
  })

  it("FEAT-ACCOUNTS-AC18: the transaction picker offers exactly the core's targets", async () => {
    usePrefsStoreExpert()
    await open()
    await userEvent.click(within(dialog()).getByRole('combobox', { name: TX }))
    await settle()
    expect(screen.getAllByRole('option').map((o) => o.textContent.trim())).toEqual([
      'Opening balances',
      'Eating out',
      'Groceries',
    ])
  })

  it('plain mode leaves opening-balance accounts out of the targets (§7.5)', async () => {
    await open()
    await userEvent.click(within(dialog()).getByRole('combobox', { name: TX }))
    await settle()
    expect(screen.getAllByRole('option').map((o) => o.textContent.trim())).toEqual([
      'Eating out',
      'Groceries',
    ])
  })

  it('counts read "Move its 214 transactions to:" and "Move its 3 sub-accounts to:"; one reads singular', async () => {
    await open()
    expect(within(dialog()).getByRole('combobox', { name: TX })).toBeTruthy()
    expect(within(dialog()).getByRole('combobox', { name: SUB })).toBeTruthy()
    cleanup()
    await open({ usage: { transactions: 1, children: 1, balances: [] } })
    expect(
      within(dialog()).getByRole('combobox', { name: 'Move its 1 transaction to:' }),
    ).toBeTruthy()
    expect(
      within(dialog()).getByRole('combobox', { name: 'Move its 1 sub-account to:' }),
    ).toBeTruthy()
  })

  it('sections appear only when the account has transactions / sub-accounts', async () => {
    await open({ usage: { transactions: 0, children: 3, balances: [] } })
    expect(within(dialog()).queryByRole('combobox', { name: /transactions? to:/ })).toBeNull()
    expect(within(dialog()).getByRole('combobox', { name: SUB })).toBeTruthy()
    cleanup()
    await open({ usage: { transactions: 5, children: 0, balances: [] } })
    expect(within(dialog()).queryByRole('combobox', { name: /sub-accounts? to:/ })).toBeNull()
  })

  it('Move and delete is disabled until every shown picker has a value', async () => {
    await open()
    const button = () => within(dialog()).getByRole('button', { name: 'Move and delete' })
    expect(
      button().getAttribute('aria-disabled') ?? button().getAttribute('disabled'),
    ).not.toBeNull()
    await pick(TX, 'Eating out')
    expect(
      button().getAttribute('aria-disabled') ?? button().getAttribute('disabled'),
    ).not.toBeNull()
    await pick(SUB, 'Top level')
    expect(button().hasAttribute('disabled')).toBe(false)
    expect(button().getAttribute('aria-disabled')).not.toBe('true')
  })

  it('deleting the open account navigates to the merge target, or to Overview', async () => {
    const { router } = await open({
      path: '/accounts/restaurants',
      usage: { transactions: 214, children: 0, balances: [] },
    })
    await pick(TX, 'Eating out')
    await userEvent.click(within(dialog()).getByRole('button', { name: 'Move and delete' }))
    await settle()
    expect(router.currentRoute.value.fullPath).toBe('/accounts/eating')
    cleanup()
    const second = await open({
      path: '/accounts/restaurants',
      usage: { transactions: 0, children: 3, balances: [] },
    })
    await pick(SUB, 'Food')
    await userEvent.click(within(dialog()).getByRole('button', { name: 'Move and delete' }))
    await settle()
    expect(second.client.calls.find((c) => c.name === 'delete_account_moving')?.request).toEqual({
      id: 'restaurants',
      transactions_to: null,
      children_to: { kind: 'account', id: 'food' },
    })
    expect(second.router.currentRoute.value.fullPath).toBe('/overview')
  })

  it('account.duplicate_name from the core names the child inline', async () => {
    await open({
      usage: { transactions: 0, children: 3, balances: [] },
      over: { delete_account_moving: failWith('account.duplicate_name', { account: 'lunch' }) },
    })
    await pick(SUB, 'Top level')
    await userEvent.click(within(dialog()).getByRole('button', { name: 'Move and delete' }))
    await settle()
    expect(dialog().textContent).toContain(
      "There's already an account called 'Lunch' there. Choose another place, or rename 'Lunch' first.",
    )
    expect(screen.getByRole('dialog')).toBeTruthy()
  })
})

function usePrefsStoreExpert(): void {
  localStorage.setItem('kuducash.prefs.v1', JSON.stringify({ expert: true }))
}

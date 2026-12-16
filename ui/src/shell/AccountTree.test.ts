import { cleanup, fireEvent, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import type { AccountDto } from '@/api/generated/types'
import type { MockHandlers } from '@/api/mock'
import { resetToasts, useToast } from '@/design-system/components/toast'
import { useAccountDialogs } from '@/features/accounts/dialogs'
import { announcement } from '@/shell/announce'
import { ACCOUNTS, failWith, mountShell, openBookHandlers, settle, stubLayout } from '@/test/shell'

const COFFEE: AccountDto = {
  ...(ACCOUNTS.find((a) => a.id === 'groceries') as AccountDto),
  id: 'coffee',
  name: 'Coffee',
  parent: null,
}

/** A book whose accounts follow the commands sent, like the core would. */
async function open(over: MockHandlers = {}) {
  let accounts: AccountDto[] = [...ACCOUNTS, COFFEE]
  const patch = (id: string, change: Partial<AccountDto>) => {
    accounts = accounts.map((a) => (a.id === id ? { ...a, ...change } : a))
    return { value: accounts.find((a) => a.id === id) as AccountDto, seq: 1 }
  }
  const mounted = await mountShell({
    path: '/overview',
    handlers: openBookHandlers({
      list_accounts: (r) => ({ total: accounts.length, offset: r.offset, rows: accounts }),
      account_usage: () => ({ transactions: 0, children: 0, balances: [] }),
      account_targets: (r) => (r.id === 'coffee' ? ['food', 'groceries'] : []),
      rename_account: (r) => patch(r.id, { name: r.name }),
      move_account: (r) => patch(r.id, { parent: r.parent }),
      set_account_hidden: (r) => patch(r.id, { hidden: r.hidden }),
      delete_account: (r) => {
        accounts = accounts.filter((a) => a.id !== r.id)
        return { value: null, seq: 1 }
      },
      undo: () => ({ value: { key: 'history.hide_account', params: {} }, seq: 2 }),
      ...over,
    }),
  })
  return mounted
}

const tree = () => screen.getByRole('tree')
const row = (name: string | RegExp) =>
  within(tree()).getByRole('treeitem', {
    name: typeof name === 'string' ? new RegExp(`^${name}`) : name,
  })

/** Focuses the tree with `name` as its active row, using type-ahead and arrows. */
async function focusRow(name: string): Promise<void> {
  tree().focus()
  for (let i = 0; i < 30; i++) {
    const id = tree().getAttribute('aria-activedescendant') ?? ''
    const label = document.getElementById(id)?.querySelector('.account-tree__name')?.textContent
    if (label === name) return
    await userEvent.keyboard('{ArrowDown}')
  }
  throw new Error(`row ${name} not reached`)
}

function dataTransfer() {
  const data = new Map<string, string>()
  return {
    dropEffect: 'none',
    effectAllowed: 'all',
    setData: (k: string, v: string) => data.set(k, v),
    getData: (k: string) => data.get(k) ?? '',
  }
}

/** The newest toast; the host renders it in a portal. */
function lastToast() {
  const toast = useToast().toasts.value.at(-1)
  if (!toast) throw new Error('no toast')
  return toast
}

describe('account tree interactions', () => {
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

  it('FEAT-ACCOUNTS-AC21: F2 turns the name into a field; Enter sends rename_account; Esc sends nothing and restores', async () => {
    const { client } = await open()
    await focusRow('Cash')
    await userEvent.keyboard('{F2}')
    const input = within(row('Cash')).getByRole('textbox', { name: 'Name' })
    expect(document.activeElement).toBe(input)
    await userEvent.clear(input)
    await userEvent.type(input, 'Wallet{Enter}')
    await settle()
    expect(client.calls.find((c) => c.name === 'rename_account')?.request).toEqual({
      id: 'cash',
      name: 'Wallet',
    })
    expect(row('Wallet')).toBeTruthy()
    expect(document.activeElement).toBe(tree())
    await focusRow('Wallet')
    await userEvent.keyboard('{F2}')
    const again = within(row('Wallet')).getByRole('textbox', { name: 'Name' })
    await userEvent.type(again, 'xyz{Escape}')
    await settle()
    expect(client.calls.filter((c) => c.name === 'rename_account')).toHaveLength(1)
    expect(within(tree()).queryByRole('textbox')).toBeNull()
    expect(row('Wallet')).toBeTruthy()
  })

  it('rename ends when the field loses focus: click another row, then the arrow keys work', async () => {
    const { client } = await open()
    await focusRow('Cash')
    await userEvent.keyboard('{F2}')
    const input = within(row('Cash')).getByRole('textbox', { name: 'Name' })
    await userEvent.type(input, 'xyz')
    await userEvent.click(row('Checking'))
    await settle()
    expect(within(tree()).queryByRole('textbox')).toBeNull()
    expect(client.calls.filter((c) => c.name === 'rename_account')).toHaveLength(0)
    // The click opened Checking; back on the tree, its keys work again.
    tree().focus()
    const before = tree().getAttribute('aria-activedescendant')
    await userEvent.keyboard('{ArrowDown}')
    expect(tree().getAttribute('aria-activedescendant')).not.toBe(before)
  })

  it('F2 rename refuses an empty or duplicate name and stays editing', async () => {
    const { client } = await open({ rename_account: failWith('account.duplicate_name') })
    await focusRow('Cash')
    await userEvent.keyboard('{F2}')
    const input = within(row('Cash')).getByRole('textbox', { name: 'Name' })
    await userEvent.clear(input)
    await userEvent.type(input, '   {Enter}')
    await settle()
    expect(client.calls.filter((c) => c.name === 'rename_account')).toHaveLength(0)
    expect(input.getAttribute('aria-invalid')).toBe('true')
    expect(tree().textContent).toContain('Enter a name.')
    await userEvent.clear(input)
    await userEvent.type(input, 'Checking{Enter}')
    await settle()
    const field = within(tree()).getByRole('textbox', { name: 'Name' })
    expect(field.getAttribute('aria-invalid')).toBe('true')
    expect(tree().textContent).toContain(
      'Another account in the same place already has this name. Choose a different name.',
    )
    await userEvent.keyboard('{Escape}')
    await settle()
    expect(row('Cash')).toBeTruthy()
  })

  it('FEAT-ACCOUNTS-AC16: Delete on an account without transactions or children deletes it without a dialog, with Undo', async () => {
    const { client } = await open()
    await focusRow('Coffee')
    await userEvent.keyboard('{Delete}')
    await settle()
    expect(client.calls.find((c) => c.name === 'delete_account')?.request).toEqual({ id: 'coffee' })
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(within(tree()).queryByRole('treeitem', { name: /^Coffee/ })).toBeNull()
    expect(lastToast().text).toContain("Deleted 'Coffee'")
    expect(lastToast().action?.label).toBe('Undo')
    await lastToast().action?.run()
    await settle()
    expect(client.calls.some((c) => c.name === 'undo')).toBe(true)
  })

  it('Delete on an account with transactions opens Delete account…', async () => {
    const { client } = await open({
      account_usage: () => ({ transactions: 3, children: 0, balances: [] }),
    })
    await focusRow('Coffee')
    await userEvent.keyboard('{Delete}')
    await settle()
    expect(client.calls.some((c) => c.name === 'delete_account')).toBe(false)
    expect(useAccountDialogs().open).toEqual({ kind: 'delete', id: 'coffee', merge: false })
  })

  it('FEAT-ACCOUNTS-AC12: dragging Coffee onto Food moves it and offers Undo', async () => {
    const { client } = await open()
    const dt = dataTransfer()
    await fireEvent.dragStart(row('Coffee'), { dataTransfer: dt })
    await settle()
    await fireEvent.dragOver(row('Food'), { dataTransfer: dt })
    expect(dt.dropEffect).toBe('move')
    expect(row('Food').getAttribute('data-drop')).toBe('valid')
    await fireEvent.drop(row('Food'), { dataTransfer: dt })
    await settle()
    expect(client.calls.find((c) => c.name === 'move_account')?.request).toEqual({
      id: 'coffee',
      parent: 'food',
    })
    expect(lastToast().text).toContain("Moved 'Coffee' into Food")
  })

  it('FEAT-ACCOUNTS-AC12: dragging Coffee over Checking refuses with the reason; a drop sends nothing', async () => {
    const { client } = await open()
    const dt = dataTransfer()
    await fireEvent.dragStart(row('Coffee'), { dataTransfer: dt })
    await settle()
    await fireEvent.dragOver(row('Checking'), { dataTransfer: dt })
    expect(dt.dropEffect).toBe('none')
    expect(screen.getByRole('tooltip').textContent).toContain(
      'Only accounts of the same type group can hold it.',
    )
    await settle()
    expect(announcement.value).toBe('Only accounts of the same type group can hold it.')
    await fireEvent.dragOver(row('Coffee'), { dataTransfer: dt })
    expect(screen.getByRole('tooltip').textContent).toContain("An account can't go inside itself.")
    await fireEvent.drop(row('Checking'), { dataTransfer: dt })
    await settle()
    expect(client.calls.some((c) => c.name === 'move_account')).toBe(false)
    expect(screen.queryByRole('tooltip')).toBeNull()
  })

  it('dropping on the own group header moves to top level', async () => {
    const { client } = await open()
    await focusRow('Food')
    await userEvent.keyboard('{ArrowRight}')
    const dt = dataTransfer()
    await fireEvent.dragStart(row('Groceries'), { dataTransfer: dt })
    await settle()
    await fireEvent.dragOver(row(/^Categories/), { dataTransfer: dt })
    expect(dt.dropEffect).toBe('move')
    await fireEvent.drop(row(/^Categories/), { dataTransfer: dt })
    await settle()
    expect(client.calls.find((c) => c.name === 'move_account')?.request).toEqual({
      id: 'groceries',
      parent: null,
    })
    expect(lastToast().text).toContain("Moved 'Groceries' to the top level")
  })

  it('FEAT-ACCOUNTS-AC15: Hide removes the row, says what it still holds, and Undo sends undo', async () => {
    const { client } = await open({
      account_usage: () => ({
        transactions: 4,
        children: 0,
        balances: [{ amount: '120.00', commodity: 'c-eur' }],
      }),
    })
    await focusRow('Savings')
    await userEvent.keyboard('{Shift>}{F10}{/Shift}')
    await settle()
    await userEvent.click(screen.getByRole('menuitem', { name: 'Hide' }))
    await settle()
    expect(client.calls.find((c) => c.name === 'set_account_hidden')?.request).toEqual({
      id: 'savings',
      hidden: true,
    })
    expect(within(tree()).queryByRole('treeitem', { name: /^Savings/ })).toBeNull()
    expect(lastToast().text.replace(/[\u00a0\u202f]/g, ' ')).toContain(
      "Hid 'Savings'. It still holds €120.00, which keeps counting in your totals.",
    )
    expect(lastToast().action?.label).toBe('Undo')
    await lastToast().action?.run()
    await settle()
    expect(client.calls.some((c) => c.name === 'undo')).toBe(true)
  })

  it('Shift+F10 opens the context menu with the §8 items', async () => {
    await open()
    await focusRow('Checking')
    await userEvent.keyboard('{Shift>}{F10}{/Shift}')
    await settle()
    expect(screen.getAllByRole('menuitem').map((m) => m.textContent.trim())).toEqual([
      'Open',
      'Add sub-account…',
      'Edit account…',
      'Show account history',
      'Reconcile…',
      'Import statement…',
      'Rename',
      'Move to…',
      'Merge into…',
      'Hide',
      'Delete account…',
    ])
  })

  it("the empty tree's Add account opens the dialog (FEAT-ACCOUNTS UX notes)", async () => {
    await open({ list_accounts: () => ({ total: 0, offset: 0, rows: [] }) })
    await userEvent.click(screen.getByRole('button', { name: 'Add account' }))
    await settle()
    const dialog = screen.getByRole('dialog')
    expect(within(dialog).getByRole('heading', { name: 'Add account' })).toBeTruthy()
  })
})

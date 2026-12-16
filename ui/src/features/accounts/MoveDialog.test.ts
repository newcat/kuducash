import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import type { AccountDto } from '@/api/generated/types'
import type { MockHandlers } from '@/api/mock'
import { resetToasts, useToast } from '@/design-system/components/toast'
import { ACCOUNTS, failWith, openBookHandlers } from '@/test/book'
import { settle, stubLayout } from '@/test/dom'
import { mountComponent } from '@/test/mount'
import AccountDialogHost from './AccountDialogHost.vue'
import { useAccountDialogs } from './dialogs'

const COFFEE: AccountDto = {
  ...(ACCOUNTS.find((a) => a.id === 'groceries') as AccountDto),
  id: 'coffee',
  name: 'Coffee',
  parent: null,
}

async function open(over: MockHandlers = {}) {
  const mounted = await mountComponent(AccountDialogHost, {
    path: '/overview',
    handlers: openBookHandlers({
      list_accounts: (r) => ({ total: 15, offset: r.offset, rows: [...ACCOUNTS, COFFEE] }),
      account_targets: () => ['food', 'groceries'],
      move_account: (r) => ({ value: { ...COFFEE, parent: r.parent }, seq: 1 }),
      ...over,
    }),
  })
  useAccountDialogs().openMove('coffee')
  await settle()
  return mounted
}

/** The newest toast; the host renders it in a portal. */
function lastToast() {
  const toast = useToast().toasts.value.at(-1)
  if (!toast) throw new Error('no toast')
  return toast
}

describe('Move to…', () => {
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

  it('FEAT-ACCOUNTS-AC13: the picker lists only valid parents and Top level; the keyboard moves Coffee into Food', async () => {
    const { client } = await open()
    const dialog = screen.getByRole('dialog', { name: "Move 'Coffee'" })
    const inside = within(dialog).getByRole('combobox', { name: 'Inside' })
    inside.focus()
    await userEvent.keyboard('{ArrowDown}')
    await settle()
    expect(screen.getAllByRole('option').map((o) => o.textContent.trim())).toEqual([
      'Top level',
      'Food',
      'Groceries',
    ])
    await userEvent.keyboard('{ArrowDown}{Enter}')
    await settle()
    expect((inside as HTMLInputElement).value).toBe('Food')
    await userEvent.click(within(dialog).getByRole('button', { name: 'Move' }))
    await settle()
    expect(client.calls.find((c) => c.name === 'move_account')?.request).toEqual({
      id: 'coffee',
      parent: 'food',
    })
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(lastToast().text).toContain("Moved 'Coffee' into Food")
  })

  it('FEAT-ACCOUNTS-AC14: a name collision at the target is inline, and the dialog stays open', async () => {
    await open({ move_account: failWith('account.duplicate_name') })
    const dialog = screen.getByRole('dialog', { name: "Move 'Coffee'" })
    await userEvent.click(within(dialog).getByRole('combobox', { name: 'Inside' }))
    await settle()
    await userEvent.click(screen.getByRole('option', { name: 'Food' }))
    await settle()
    await userEvent.click(within(dialog).getByRole('button', { name: 'Move' }))
    await settle()
    expect(dialog.textContent).toContain("There's already an account called 'Coffee' inside Food.")
    expect(screen.getByRole('dialog', { name: "Move 'Coffee'" })).toBeTruthy()
  })
})

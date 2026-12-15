import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { KuduCashError } from '@/api/errors'
import type { StartingBalanceRowDto } from '@/api/generated/types'
import type { MockHandlers } from '@/api/mock'
import { useCommandRegistry } from '@/commands/registry'
import { resetToasts, useToast } from '@/design-system/components/toast'
import { failWith, mountShell, openBookHandlers, settle, stubLayout } from '@/test/shell'

const ROWS: StartingBalanceRowDto[] = [
  { account: 'checking', transaction: 'tx-1', amount: '1250.00', date: '2026-11-01' },
  { account: 'card', transaction: 'tx-2', amount: '-312.40', date: '2026-11-01' },
]

async function open(over: MockHandlers = {}, path = '/settings/book') {
  return mountShell({
    path,
    handlers: openBookHandlers({
      starting_balances: () => ROWS,
      set_starting_balance: () => ({ value: 'tx-1', seq: 1 }),
      delete_transaction: () => ({ value: null, seq: 1 }),
      ...over,
    }),
  })
}

const section = () => screen.getByRole('region', { name: 'Starting balances' })
const norm = (s: string | null | undefined) => (s ?? '').replace(/[  ]/g, ' ')
const lastToast = () => useToast().toasts.value.at(-1)
const rowOf = (name: string) =>
  within(section())
    .getAllByRole('row')
    .find((r) => r.textContent.includes(name)) as HTMLElement

describe('Settings → Book → Starting balances', () => {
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

  it('lists account, amount with its direction label, and date', async () => {
    await open()
    expect(norm(rowOf('Checking').textContent)).toContain('€1,250.00 Money in')
    expect(norm(rowOf('Credit card').textContent)).toContain('€312.40 Charge')
    expect(norm(rowOf('Checking').textContent)).toContain('Nov 1, 2026')
  })

  it('FEAT-ACCOUNTS-AC19: changing Checking from 1,250.00 to 1,300.00 sends set_starting_balance; the toast offers Undo', async () => {
    const { client } = await open()
    await userEvent.click(within(rowOf('Checking')).getByRole('button', { name: 'Edit' }))
    await settle()
    const dialog = screen.getByRole('dialog', { name: 'Starting balance of Checking' })
    const amount = within(dialog).getByLabelText('Starting balance')
    await userEvent.clear(amount)
    await userEvent.type(amount, '1,300.00')
    await userEvent.click(within(dialog).getByRole('button', { name: 'Save' }))
    await settle()
    expect(client.calls.find((c) => c.name === 'set_starting_balance')?.request).toEqual({
      account: 'checking',
      transaction: 'tx-1',
      amount: '1300.00',
      as_of: '2026-11-01',
      labels: { account_name: 'Starting balances', description: 'Starting balance' },
    })
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(lastToast()?.text).toBe("Changed the starting balance of 'Checking'")
    expect(lastToast()?.action?.label).toBe('Undo')
  })

  it('FEAT-ACCOUNTS 4.1: typing -50 for Checking picks Money out, shows 50.00 and sends -50.00', async () => {
    const { client } = await open()
    await userEvent.click(within(rowOf('Checking')).getByRole('button', { name: 'Edit' }))
    await settle()
    const dialog = screen.getByRole('dialog', { name: 'Starting balance of Checking' })
    const amount = within(dialog).getByLabelText('Starting balance')
    await userEvent.clear(amount)
    await userEvent.type(amount, '-50')
    await userEvent.tab()
    await settle()
    expect((amount as HTMLInputElement).value).toBe('50.00')
    expect(within(dialog).getByRole('combobox', { name: 'Direction' }).textContent).toContain(
      'Money out',
    )
    await userEvent.click(within(dialog).getByRole('button', { name: 'Save' }))
    await settle()
    expect(
      (client.calls.find((c) => c.name === 'set_starting_balance')?.request as { amount: string })
        .amount,
    ).toBe('-50.00')
  })

  it('Remove sends delete_transaction for that row, with Undo', async () => {
    const { client } = await open()
    await userEvent.click(within(rowOf('Credit card')).getByRole('button', { name: 'Remove' }))
    await settle()
    expect(client.calls.find((c) => c.name === 'delete_transaction')?.request).toEqual({
      id: 'tx-2',
    })
    expect(lastToast()?.text).toBe("Removed the starting balance of 'Credit card'")
    expect(lastToast()?.action?.label).toBe('Undo')
  })

  it('Add offers only currency accounts of Asset/Liability without a starting balance and sends transaction null', async () => {
    const { client } = await open()
    await userEvent.click(within(section()).getByRole('button', { name: 'Add' }))
    await settle()
    const dialog = screen.getByRole('dialog', { name: 'Add a starting balance' })
    await userEvent.click(within(dialog).getByRole('combobox', { name: 'Account' }))
    await settle()
    expect(screen.getAllByRole('option').map((o) => o.textContent.trim())).toEqual([
      'Ärzte',
      'Auto',
      'Bank 2',
      'Bank 10',
      'Cash',
      'Savings',
    ])
    await userEvent.click(screen.getByRole('option', { name: 'Cash' }))
    await settle()
    await userEvent.type(within(dialog).getByLabelText('Starting balance'), '50')
    await userEvent.click(within(dialog).getByRole('button', { name: 'Add' }))
    await settle()
    expect(client.calls.find((c) => c.name === 'set_starting_balance')?.request).toMatchObject({
      account: 'cash',
      transaction: null,
      amount: '50.00',
    })
    expect(lastToast()?.text).toBe("Added a starting balance to 'Cash'")
  })

  it('empty state text', async () => {
    await open({ starting_balances: () => [] })
    expect(section().textContent).toContain(
      'No starting balances yet. Add one for any account that had money in it before you started using KuduCash.',
    )
    expect(within(section()).getByRole('button', { name: 'Add' })).toBeTruthy()
  })

  it('loading skeleton and error with Retry', async () => {
    let fail = true
    await open({
      starting_balances: () => {
        // A core error isn't retried, so the error state shows at once.
        if (fail) throw new KuduCashError('api.internal')
        return ROWS
      },
    })
    expect(section().textContent).toContain("The starting balances couldn't be loaded.")
    fail = false
    await userEvent.click(within(section()).getByRole('button', { name: 'Try again' }))
    await settle()
    expect(rowOf('Checking')).toBeTruthy()
    cleanup()
    await open({ starting_balances: () => new Promise(() => undefined) })
    expect(section().querySelector('.k-skeleton, [data-skeleton]')).not.toBeNull()
  })

  it('settings.startingBalances opens /settings/book and focuses the Starting balances heading', async () => {
    const { router } = await open({}, '/overview')
    await useCommandRegistry().byId('settings.startingBalances')?.run()
    await settle()
    expect(router.currentRoute.value.fullPath).toBe('/settings/book#starting-balances')
    expect(document.activeElement?.tagName).toBe('H2')
    expect(document.activeElement?.textContent).toBe('Starting balances')
  })

  it('a refused amount is shown inline', async () => {
    await open({ set_starting_balance: failWith('account.starting_balance_zero') })
    await userEvent.click(within(section()).getByRole('button', { name: 'Add' }))
    await settle()
    const dialog = screen.getByRole('dialog', { name: 'Add a starting balance' })
    await userEvent.click(within(dialog).getByRole('combobox', { name: 'Account' }))
    await settle()
    await userEvent.click(screen.getByRole('option', { name: 'Cash' }))
    await settle()
    await userEvent.click(within(dialog).getByRole('button', { name: 'Add' }))
    await settle()
    expect(dialog.textContent).toContain('Enter an amount for the starting balance.')
  })
})

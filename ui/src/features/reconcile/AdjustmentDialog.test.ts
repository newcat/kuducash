import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import type { AccountDto } from '@/api/generated/types'
import { resetToasts } from '@/design-system/components/toast'
import type { MockHandlers } from '@/api/mock'
import { ACCOUNTS, failWith, mountShell, settle, stubLayout } from '@/test/shell'
import { AC3_ROWS, reconcileBook } from './testing'

const groceries = ACCOUNTS.find((a) => a.id === 'groceries') as AccountDto
const FEES: AccountDto = { ...groceries, id: 'fees', name: 'Bank fees' }
const statement = { date: '2026-11-30', ending_balance: '1411.70' }

/** AC3's rows all ticked, against an ending balance €4.20 higher: the difference is 4.20. */
async function openAdjustment(over: MockHandlers = {}) {
  const accounts = [
    ...ACCOUNTS.map((a) => (a.id === 'checking' ? { ...a, pending_statement: statement } : a)),
    FEES,
  ]
  const book = reconcileBook({
    statement,
    accounts,
    rows: AC3_ROWS.map((r) => ({ ...r, ticked: true })),
    over: {
      account_targets: (r) => (r.purpose === 'reconcile_adjustment' ? ['groceries', 'fees'] : []),
      add_reconcile_adjustment: () => ({
        value: {
          id: 'adj',
          currency: 'c-eur',
          post_date: '2026-11-30',
          entered_at: '2026-12-09T10:00:00Z',
          number: null,
          description: 'Reconciliation adjustment',
          notes: null,
          splits: [],
          void: null,
        },
        seq: 20,
      }),
      ...over,
    },
  })
  const mounted = await mountShell({
    path: '/accounts/checking/reconcile',
    handlers: book.handlers,
  })
  await settle()
  await userEvent.click(screen.getByRole('button', { name: 'Add an adjustment…' }))
  await settle()
  return { ...mounted, dialog: screen.getByRole('dialog', { name: 'Add an adjustment' }) }
}

describe('AdjustmentDialog', () => {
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

  it("FEAT-RECONCILE-AC6: 'Book the difference of €4.20 as a transaction?', no default category, the description 'Reconciliation adjustment', and the statement date shown; saving with Bank fees sends the request and closes", async () => {
    const { dialog, client } = await openAdjustment()
    expect(within(dialog).getByText('Book the difference of €4.20 as a transaction?')).toBeTruthy()
    const category = within(dialog).getByRole('combobox', { name: 'Category' })
    expect((category as HTMLInputElement).value).toBe('')
    const description = within(dialog).getByRole('textbox', { name: 'Description' })
    expect((description as HTMLInputElement).value).toBe('Reconciliation adjustment')
    expect(within(dialog).getByText('Dated Nov 30, 2026, the statement date')).toBeTruthy()
    await userEvent.click(category)
    await settle()
    await userEvent.click(screen.getByRole('option', { name: 'Bank fees' }))
    await userEvent.click(within(dialog).getByRole('button', { name: 'Book the difference' }))
    await settle()
    expect(
      client.calls.filter((c) => c.name === 'add_reconcile_adjustment').map((c) => c.request),
    ).toEqual([
      {
        account: 'checking',
        category: 'fees',
        description: 'Reconciliation adjustment',
        include_later: false,
        expected_difference: '4.20',
      },
    ])
    expect(screen.queryByRole('dialog', { name: 'Add an adjustment' })).toBeNull()
  })

  it('Save is disabled until a category is chosen', async () => {
    const { dialog } = await openAdjustment()
    const save = within(dialog).getByRole('button', { name: 'Book the difference' })
    expect(save).toHaveProperty('disabled', true)
    await userEvent.click(within(dialog).getByRole('combobox', { name: 'Category' }))
    await settle()
    await userEvent.click(screen.getByRole('option', { name: 'Bank fees' }))
    expect(save).toHaveProperty('disabled', false)
  })

  it('the category list holds only the targets the core returned', async () => {
    const { dialog, client } = await openAdjustment()
    expect(client.calls.find((c) => c.name === 'account_targets')?.request).toEqual({
      id: 'checking',
      purpose: 'reconcile_adjustment',
    })
    await userEvent.click(within(dialog).getByRole('combobox', { name: 'Category' }))
    await settle()
    expect(screen.getAllByRole('option').map((o) => o.textContent.trim())).toEqual([
      'Bank fees',
      'Groceries',
    ])
  })

  it('a difference that changed meanwhile keeps the dialog open with the message and refetches the summary (final review)', async () => {
    const { dialog, client } = await openAdjustment({
      add_reconcile_adjustment: failWith('reconcile.difference_changed'),
    })
    await userEvent.click(within(dialog).getByRole('combobox', { name: 'Category' }))
    await settle()
    await userEvent.click(screen.getByRole('option', { name: 'Bank fees' }))
    const summaries = client.calls.filter((c) => c.name === 'reconcile_summary').length
    await userEvent.click(within(dialog).getByRole('button', { name: 'Book the difference' }))
    await settle()
    expect(screen.getByRole('dialog', { name: 'Add an adjustment' })).toBeTruthy()
    expect(within(dialog).getByText(/The difference changed since this dialog opened/)).toBeTruthy()
    expect(client.calls.filter((c) => c.name === 'reconcile_summary').length).toBeGreaterThan(
      summaries,
    )
  })
})

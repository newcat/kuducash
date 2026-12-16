import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import type { ReconcileStartDto } from '@/api/generated/types'
import type { MockHandlers } from '@/api/mock'
import { localToday } from '@/api/queries'
import { resetToasts } from '@/design-system/components/toast'
import { PREFS_KEY } from '@/stores/prefs'
import { failWith } from '@/test/book'
import { settle, stubLayout } from '@/test/dom'
import { mountComponent } from '@/test/mount'
import { useReconcileDialog } from './dialog'
import StatementDialogHost from './StatementDialogHost.vue'
import { reconcileHandlers } from './testing'

function start(over: Partial<ReconcileStartDto> = {}): ReconcileStartDto {
  return {
    default_date: '2026-11-30',
    field_balance: null,
    reconciled_balance: '0',
    last: null,
    changed: null,
    since: null,
    ...over,
  }
}

async function openDialog(account: string, over: MockHandlers = {}) {
  const mounted = await mountComponent(StatementDialogHost, {
    path: `/accounts/${account}`,
    handlers: reconcileHandlers({ ...over }),
  })
  useReconcileDialog().open(account)
  await settle()
  const name = account === 'card' ? 'Reconcile Credit card' : 'Reconcile Checking'
  return { ...mounted, dialog: screen.getByRole('dialog', { name }) }
}

const startCalls = (client: { calls: { name: string; request: unknown }[] }) =>
  client.calls.filter((c) => c.name === 'start_reconciliation').map((c) => c.request)

describe('StatementDialog', () => {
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

  it("FEAT-RECONCILE-AC1: in December 2026, date 30 Nov 2026, empty balance, 'Starting from €0.00, not reconciled before'", async () => {
    const { dialog, client } = await openDialog('checking', { reconcile_start: () => start() })
    expect(client.calls.find((c) => c.name === 'reconcile_start')?.request).toEqual({
      account: 'checking',
      sign: 'plain',
      today: localToday(),
    })
    expect(within(dialog).getByText('Starting from €0.00, not reconciled before')).toBeTruthy()
    const balance = within(dialog).getByRole('textbox', { name: 'Balance on statement' })
    expect((balance as HTMLInputElement).value).toBe('')
    expect(within(dialog).getByRole('button', { name: 'Continue' })).toHaveProperty(
      'disabled',
      true,
    )
    await userEvent.type(balance, '1407.50')
    await userEvent.click(within(dialog).getByRole('button', { name: 'Continue' }))
    await settle()
    expect(startCalls(client)).toEqual([
      {
        account: 'checking',
        input: { date: '2026-11-30', balance: '1407.50', sign: 'plain' },
      },
    ])
  })

  it("FEAT-RECONCILE-AC2: a credit card labels the field 'Amount owed on statement' and sends 312.40 with sign plain", async () => {
    const { dialog, client } = await openDialog('card', { reconcile_start: () => start() })
    await userEvent.type(
      within(dialog).getByRole('textbox', { name: 'Amount owed on statement' }),
      '312.40',
    )
    await userEvent.click(within(dialog).getByRole('button', { name: 'Continue' }))
    await settle()
    expect(startCalls(client)[0]).toEqual({
      account: 'card',
      input: { date: '2026-11-30', balance: '312.40', sign: 'plain' },
    })
  })

  it('FEAT-RECONCILE-AC7: a pending statement pre-fills the date and balance; Continue opens the reconcile view', async () => {
    const { dialog, client, router } = await openDialog('checking', {
      reconcile_start: () => start({ default_date: '2026-12-03', field_balance: '1407.50' }),
    })
    const balance = within(dialog).getByRole('textbox', { name: 'Balance on statement' })
    expect((balance as HTMLInputElement).value).toBe('1,407.50')
    await userEvent.click(within(dialog).getByRole('button', { name: 'Continue' }))
    await settle()
    expect(startCalls(client)[0]).toEqual({
      account: 'checking',
      input: { date: '2026-12-03', balance: '1407.50', sign: 'plain' },
    })
    expect(router.currentRoute.value.path).toBe('/accounts/checking/reconcile')
    expect(screen.queryByRole('dialog')).toBeNull()
  })

  it('FEAT-RECONCILE-AC10 / FEAT-HISTORY-AC13: the warning names €2,840.10 and €2,790.10, and Show changes closes the dialog and opens the filtered history', async () => {
    const { dialog, router } = await openDialog('checking', {
      reconcile_start: () =>
        start({
          default_date: '2026-12-09',
          reconciled_balance: '2790.10',
          last: { date: '2026-10-31', ending_balance: '2840.10' },
          changed: { was: '2840.10', now: '2790.10' },
          since: 7,
        }),
    })
    expect(
      within(dialog).getByText(
        'Since your last reconciliation, reconciled transactions changed: the reconciled balance was €2,840.10 and is now €2,790.10.',
      ),
    ).toBeTruthy()
    expect(
      within(dialog).getByText('Starting from €2,790.10, reconciled on Oct 31, 2026'),
    ).toBeTruthy()
    await userEvent.click(within(dialog).getByRole('button', { name: 'Show changes' }))
    await settle()
    expect(screen.queryByRole('dialog', { name: 'Reconcile Checking' })).toBeNull()
    expect(router.currentRoute.value.path).toBe('/history')
    expect(router.currentRoute.value.query).toEqual({ account: 'checking', reconciled_since: '7' })
  })

  it('a balance that is not a number shows the field error and keeps Continue disabled', async () => {
    const { dialog } = await openDialog('checking', { reconcile_start: () => start() })
    const balance = within(dialog).getByRole('textbox', { name: 'Balance on statement' })
    await userEvent.type(balance, 'abc')
    await userEvent.tab()
    expect(within(dialog).getByText(/doesn't look like an amount/)).toBeTruthy()
    expect(within(dialog).getByRole('button', { name: 'Continue' })).toHaveProperty(
      'disabled',
      true,
    )
  })

  it('a failed save keeps the dialog open with the message', async () => {
    const { dialog, router } = await openDialog('checking', {
      reconcile_start: () => start({ field_balance: '1.00' }),
      start_reconciliation: failWith('reconcile.not_available'),
    })
    await userEvent.click(within(dialog).getByRole('button', { name: 'Continue' }))
    await settle()
    expect(screen.getByRole('dialog', { name: 'Reconcile Checking' })).toBeTruthy()
    expect(within(dialog).getByText(/can't be reconciled/)).toBeTruthy()
    expect(router.currentRoute.value.path).toBe('/accounts/checking')
  })

  it('expert mode labels the field in raw signs and shows the plain reading as a hint', async () => {
    localStorage.setItem(PREFS_KEY, JSON.stringify({ expert: true }))
    const { dialog } = await openDialog('card', { reconcile_start: () => start() })
    const field = within(dialog).getByRole('textbox', { name: 'Ending balance (debit positive)' })
    await userEvent.type(field, '-312.40')
    expect(within(dialog).getByText('Amount owed: €312.40')).toBeTruthy()
  })
})

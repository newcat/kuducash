import { cleanup, screen, waitFor, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { OcashError } from '@/api/errors'
import type {
  CommodityDto,
  EntryFormDto,
  EntryFormRequest,
  RegisterEntryDto,
  SaveEntryRequest,
} from '@/api/generated/types'
import type { MockHandlers } from '@/api/mock'
import { localToday } from '@/api/queries'
import { useCommandRegistry } from '@/commands/registry'
import { resetToasts } from '@/design-system/components/toast'
import { discardRequest } from '@/shell/session'
import { useConnectionStore } from '@/stores/connection'
import { useDraftsStore } from '@/stores/drafts'
import { PREFS_KEY } from '@/stores/prefs'
import { ACCOUNTS, mountShell, openBookHandlers, settle, stubLayout } from '@/test/shell'

const EUR = 'c-eur'
const COMMODITIES: CommodityDto[] = [
  { id: EUR, namespace: 'CURRENCY', symbol: 'EUR', name: 'Euro', scale: 2, is_currency: true },
]

interface Txn {
  id: string
  date: string
  description: string
  other: string
  value: string
  status?: RegisterEntryDto['status']
  voided?: boolean
}
const TXNS: Txn[] = [
  { id: 't1', date: '2026-03-02', description: 'REWE Markt', other: 'groceries', value: '-42.50' },
  {
    id: 't2',
    date: '2026-03-01',
    description: 'Salary',
    other: 'salary',
    value: '2400.00',
    status: 'reconciled',
  },
  {
    id: 't3',
    date: '2026-02-27',
    description: 'Old rent',
    other: 'groceries',
    value: '-900.00',
    voided: true,
  },
]

function entryOf(t: Txn): RegisterEntryDto {
  const amount = t.voided ? '0' : t.value
  return {
    transaction: {
      id: t.id,
      currency: EUR,
      post_date: t.date,
      entered_at: '2026-03-01T10:00:00Z',
      number: t.id === 't1' ? '17' : null,
      description: t.description,
      notes: null,
      splits: [
        {
          id: `${t.id}-a`,
          account: 'checking',
          memo: '',
          action: '',
          value: amount,
          amount,
          reconcile: { kind: t.status === 'reconciled' ? 'reconciled' : 'not_reconciled' },
        },
        {
          id: `${t.id}-b`,
          account: t.other,
          memo: '',
          action: '',
          value: amount.startsWith('-') ? amount.slice(1) : `-${amount}`,
          amount: amount.startsWith('-') ? amount.slice(1) : `-${amount}`,
          reconcile: { kind: 'not_reconciled' },
        },
      ],
      void: t.voided ? { reason: 'mistake', voided_at: '2026-03-01T10:00:00Z' } : null,
    },
    amounts: [{ amount, commodity: EUR }],
    balance: amount,
    status: t.status ?? 'not_reconciled',
    voided_amounts: t.voided ? [{ amount: t.value, commodity: EUR }] : [],
    security: null,
  } as RegisterEntryDto
}

function formOf(t: Txn): EntryFormDto {
  return {
    transaction: t.id,
    account: 'checking',
    sign: 'plain',
    post_date: t.date,
    number: t.id === 't1' ? '17' : null,
    description: t.description,
    total: { value: t.value, amount: null },
    memo: '',
    lines: [
      { split: `${t.id}-b`, account: t.other, memo: '', portion: { value: t.value, amount: null } },
    ],
  }
}

function book(over: MockHandlers = {}) {
  const saved: SaveEntryRequest[] = []
  const asked: EntryFormRequest[] = []
  const rows = TXNS.map(entryOf)
  const handlers = openBookHandlers({
    list_accounts: (r) => ({ total: ACCOUNTS.length, offset: r.offset, rows: ACCOUNTS }),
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
    entry_form: (r) => {
      asked.push(r)
      const t = TXNS.find((x) => x.id === r.transaction) as Txn
      return { form: formOf(t), reconciled: t.status === 'reconciled' }
    },
    save_entry: (r) => {
      saved.push(r)
      const id = r.form.transaction ?? `n${String(saved.length)}`
      return {
        seq: saved.length,
        value: {
          transaction: { ...entryOf(TXNS[0] as Txn).transaction, id },
          reconciled_split_changed: id === 't2',
        },
      }
    },
    suggest_conversion: () => null,
    ...over,
  })
  return { handlers, saved, asked }
}

async function open(path: string, h: MockHandlers) {
  const mounted = await mountShell({ path, handlers: h })
  await settle()
  return mounted
}

const val = (el: Element) => (el as HTMLInputElement).value
const row = (text: string) =>
  screen.getAllByRole('row').find((r) => r.textContent.includes(text)) as HTMLElement
const editRow = () => screen.getByRole('group', { name: 'Edit transaction' })
const queryEditRow = () => screen.queryByRole('group', { name: 'Edit transaction' })
const editField = (name: string) => within(editRow()).getByLabelText(name)
const editDescription = () => within(editRow()).getByRole('combobox', { name: 'Description' })

/** Selects a row with a click and presses Enter on it, as a keyboard user would. */
async function editByEnter(text: string) {
  await userEvent.click(within(row(text)).getAllByRole('gridcell')[0] as HTMLElement)
  await settle()
  await userEvent.keyboard('{Enter}')
  await settle()
}

/** Leaves the edit row by clicking another row's first cell. */
async function clickRow(text: string) {
  await userEvent.click(within(row(text)).getAllByRole('gridcell')[0] as HTMLElement)
  await settle()
}

let restore: () => void
beforeEach(() => {
  localStorage.clear()
  resetToasts()
  restore = stubLayout()
})
afterEach(() => {
  // An unanswered question would carry over to the next test.
  discardRequest.value?.answer(false)
  useConnectionStore().up()
  restore()
  cleanup()
})

describe('edit rows', () => {
  it('Enter on a selected row opens it for editing with its values', async () => {
    const { handlers, asked } = book()
    await open('/accounts/checking', handlers)
    await editByEnter('REWE Markt')
    expect(val(editDescription())).toBe('REWE Markt')
    expect(val(editField('Amount'))).toBe('−42.50')
    expect(val(within(editRow()).getByRole('combobox', { name: 'Category' }))).toBe(
      'Food › Groceries',
    )
    expect(asked).toEqual([{ transaction: 't1', account: 'checking', sign: 'plain' }])
  })

  it('FEAT-REGISTER-AC12: Edit is unavailable on a voided row with "Unvoid this transaction to edit it."', async () => {
    const { handlers, asked } = book()
    await open('/accounts/checking', handlers)
    await editByEnter('Old rent')
    expect(queryEditRow()).toBeNull()
    expect(asked).toHaveLength(0)
    expect(await screen.findByText('Unvoid this transaction to edit it.')).toBeTruthy()
  })

  it('FEAT-REGISTER-AC18: Esc shows the stored values again; "Changes discarded" Undo restores the edit', async () => {
    const { handlers, saved } = book()
    await open('/accounts/checking', handlers)
    await editByEnter('REWE Markt')
    await userEvent.tripleClick(editDescription())
    await userEvent.keyboard('REWE City{Escape}')
    await settle()
    expect(queryEditRow()).toBeNull()
    expect(row('REWE Markt')).toBeTruthy()
    expect(saved).toHaveLength(0)
    expect(await screen.findByText('Changes discarded')).toBeTruthy()
    await userEvent.click(screen.getByRole('button', { name: 'Undo' }))
    await settle()
    expect(val(editDescription())).toBe('REWE City')
  })

  it('FEAT-REGISTER-AC17: an invalid edit left by clicking another row stays a draft with the badge, also in the sidebar', async () => {
    const { handlers, saved } = book()
    await open('/accounts/checking', handlers)
    await editByEnter('REWE Markt')
    await userEvent.clear(editField('Amount'))
    await clickRow('Salary')
    expect(saved).toHaveLength(0)
    expect(within(editRow()).getByText('Draft')).toBeTruthy()
    expect(editRow().textContent).toContain('Enter an amount.')
    expect(useDraftsStore().accountsWithDrafts.has('checking')).toBe(true)
    const tree = screen.getByRole('treeitem', { name: /^Checking/ })
    expect(within(tree).getByText('Draft')).toBeTruthy()
  })

  it('FEAT-REGISTER-AC17: a second edit shows "Finish or discard this transaction first" with Go to draft and Discard draft', async () => {
    const { handlers, asked } = book()
    await open('/accounts/checking', handlers)
    await editByEnter('REWE Markt')
    await userEvent.clear(editField('Amount'))
    await editByEnter('Salary')
    expect(asked.map((r) => r.transaction)).toEqual(['t1'])
    expect(editRow().textContent).toContain('Finish or discard this transaction first.')
    await userEvent.click(within(editRow()).getByRole('button', { name: 'Go to draft' }))
    await settle()
    expect(editRow().contains(document.activeElement)).toBe(true)
    // A new entry is blocked the same way.
    await userEvent.click(screen.getByRole('button', { name: 'Add transaction' }))
    await settle()
    expect(editRow().textContent).toContain('Finish or discard this transaction first.')
    await userEvent.click(within(editRow()).getByRole('button', { name: 'Discard draft' }))
    await settle()
    expect(queryEditRow()).toBeNull()
    expect(useDraftsStore().count).toBe(0)
  })

  it('FEAT-REGISTER-AC17: a valid edit saves when the row is left', async () => {
    const { handlers, saved } = book()
    await open('/accounts/checking', handlers)
    await editByEnter('REWE Markt')
    await userEvent.tripleClick(editDescription())
    await userEvent.keyboard('REWE City')
    await clickRow('Salary')
    await waitFor(() => {
      expect(saved).toHaveLength(1)
    })
    expect(saved[0]?.form).toMatchObject({ transaction: 't1', description: 'REWE City' })
    expect(saved[0]?.form.lines[0]?.split).toBe('t1-b')
    await settle()
    expect(queryEditRow()).toBeNull()
    expect(useDraftsStore().count).toBe(0)
  })

  it('the draft survives navigating to another account and back', async () => {
    const { handlers } = book()
    const { router } = await open('/accounts/checking', handlers)
    await editByEnter('REWE Markt')
    await userEvent.clear(editField('Amount'))
    await router.push('/accounts/savings')
    await settle()
    expect(useDraftsStore().accountsWithDrafts.has('checking')).toBe(true)
    await router.push('/accounts/checking')
    await settle()
    expect(within(editRow()).getByText('Draft')).toBeTruthy()
    expect(val(editDescription())).toBe('REWE Markt')
    expect(val(editField('Amount'))).toBe('')
    expect(editRow().textContent).toContain('Enter an amount.')
  })

  it('a failed save on route leave keeps a draft with the error', async () => {
    const { handlers } = book({
      save_entry: () => {
        throw new OcashError('app.book_busy')
      },
    })
    const { router } = await open('/accounts/checking', handlers)
    await editByEnter('REWE Markt')
    await userEvent.tripleClick(editDescription())
    await userEvent.keyboard('REWE City')
    await router.push('/accounts/savings')
    await settle()
    expect(useDraftsStore().count).toBe(1)
    await router.push('/accounts/checking')
    await settle()
    expect(within(editRow()).getByText('Draft')).toBeTruthy()
    expect(val(editDescription())).toBe('REWE City')
    expect(editRow().textContent).toContain('The book is being rewritten')
  })

  it('FEAT-REGISTER-AC16: editing the amount of a reconciled transaction shows the warning, saves without a dialog, and toasts "Reconciled transaction changed" with Undo', async () => {
    const { handlers, saved } = book()
    await open('/accounts/checking', handlers)
    await editByEnter('Salary')
    expect(editRow().textContent).not.toContain('This transaction is reconciled.')
    await userEvent.tripleClick(editField('Amount'))
    await userEvent.keyboard('2500')
    expect(editRow().textContent).toContain(
      'This transaction is reconciled. Changing it means your balance will no longer match the bank statement you reconciled.',
    )
    await userEvent.keyboard('{Enter}')
    await settle()
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(saved).toHaveLength(1)
    expect(await screen.findByText('Reconciled transaction changed')).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Undo' })).toBeTruthy()
    expect(queryEditRow()).toBeNull()
  })

  it('editing only the memo of a reconciled transaction shows no warning', async () => {
    const { handlers } = book()
    await open('/accounts/checking', handlers)
    await editByEnter('Salary')
    await userEvent.click(within(editRow()).getByRole('button', { name: 'Add note' }))
    await userEvent.keyboard('March')
    expect(val(editField('Note'))).toBe('March')
    expect(editRow().textContent).not.toContain('This transaction is reconciled.')
  })

  it("Duplicate pre-fills the entry row with today's date and no number, and saves nothing until Enter", async () => {
    const { handlers, saved } = book()
    await open('/accounts/checking', handlers)
    await clickRow('REWE Markt')
    await useCommandRegistry().byId('transaction.duplicate')?.run()
    await settle()
    const entry = screen.getByRole('group', { name: 'New transaction' })
    expect(val(within(entry).getByRole('combobox', { name: 'Description' }))).toBe('REWE Markt')
    expect(val(within(entry).getByLabelText('Amount'))).toBe('−42.50')
    expect(within(entry).queryByLabelText('Number')).toBeNull()
    expect(saved).toHaveLength(0)
    await userEvent.click(within(entry).getByRole('combobox', { name: 'Description' }))
    await userEvent.keyboard('{Enter}')
    await waitFor(() => {
      expect(saved).toHaveLength(1)
    })
    expect(saved[0]?.form).toMatchObject({
      transaction: null,
      number: null,
      post_date: localToday(),
      description: 'REWE Markt',
    })
    expect(saved[0]?.form.lines[0]?.split).toBeNull()
  })

  it('FEAT-REGISTER-AC24: in expert mode, an edit through Edit splits saves with update_transaction', async () => {
    localStorage.setItem(PREFS_KEY, JSON.stringify({ expert: true }))
    const updates: { id: string; draft: { splits: { account: string; value: string }[] } }[] = []
    const { handlers, saved } = book({
      update_transaction: (r) => {
        updates.push(r)
        return {
          seq: 1,
          value: {
            transaction: entryOf(TXNS[0] as Txn).transaction,
            reconciled_split_changed: false,
          },
        }
      },
    })
    await open('/accounts/checking', handlers)
    await editByEnter('REWE Markt')
    await userEvent.click(within(editRow()).getByRole('button', { name: 'Edit splits' }))
    await settle()
    await userEvent.click(editDescription())
    await userEvent.keyboard('{Enter}')
    await waitFor(() => {
      expect(updates).toHaveLength(1)
    })
    expect(saved).toHaveLength(0)
    expect(updates[0]?.id).toBe('t1')
    expect(updates[0]?.draft.splits.map((x) => [x.account, x.value])).toEqual([
      ['checking', '-42.50'],
      ['groceries', '42.50'],
    ])
  })

  it('closing the book with a draft asks through the existing dialog', async () => {
    const { handlers } = book()
    await open('/accounts/checking', handlers)
    await editByEnter('REWE Markt')
    await userEvent.clear(editField('Amount'))
    await clickRow('Salary')
    // The command waits for the answer; the dialog is what this checks.
    void useCommandRegistry().byId('book.close')?.run()
    await settle()
    expect(
      screen.getByRole('alertdialog', { name: 'Discard your unfinished transaction in Checking?' }),
    ).toBeTruthy()
  })

  describe('disconnected', () => {
    const PAUSED = 'Editing is paused until the connection is back.'
    /** The store probes the server every 2 s; it stays unreachable until the test says so. */
    const unreachable = {
      session_status: () => {
        throw new OcashError('client.network')
      },
    }

    it("FEAT-REGISTER-AC29: when the connection drops, the entry row is disabled with the hint and rows can't be edited", async () => {
      const { handlers, asked } = book(unreachable)
      await open('/accounts/checking', handlers)
      useConnectionStore().down()
      await settle()
      const entry = screen.getByRole('group', { name: 'New transaction' })
      const desc = within(entry).getByRole('combobox', { name: 'Description' })
      expect(desc.matches(':disabled')).toBe(true)
      expect(within(entry).getByLabelText('Amount').matches(':disabled')).toBe(true)
      expect(entry.textContent).toContain(PAUSED)
      await editByEnter('REWE Markt')
      expect(queryEditRow()).toBeNull()
      expect(asked).toHaveLength(0)
      // The shortcut says why, beside the entry row's own hint.
      await waitFor(() => {
        expect(screen.getAllByText(PAUSED).length).toBeGreaterThan(1)
      })
      useConnectionStore().up()
      await settle()
      expect(desc.matches(':disabled')).toBe(false)
    })

    it('FEAT-REGISTER-AC29: an open edit stays; leaving it keeps a draft; the draft is still there when the connection returns', async () => {
      const { handlers, saved } = book(unreachable)
      await open('/accounts/checking', handlers)
      await editByEnter('REWE Markt')
      await userEvent.tripleClick(editDescription())
      await userEvent.keyboard('REWE City')
      useConnectionStore().down()
      await settle()
      expect(val(editDescription())).toBe('REWE City')
      await clickRow('Salary')
      expect(saved).toHaveLength(0)
      expect(within(editRow()).getByText('Draft')).toBeTruthy()
      useConnectionStore().up()
      await settle()
      expect(within(editRow()).getByText('Draft')).toBeTruthy()
      expect(val(editDescription())).toBe('REWE City')
      expect(saved).toHaveLength(0)
      expect(useDraftsStore().count).toBe(1)
    })
  })
})

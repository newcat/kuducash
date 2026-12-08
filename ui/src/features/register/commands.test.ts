import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { AccountDto, RegisterEntryDto, RowStatusDto, SplitDto } from '@/api/generated/types'
import type { Command } from '@/commands/registry'
import { ACCOUNTS, mountShell, openBookHandlers, settle, stubLayout } from '@/test/shell'
import { registerCommands, type RegisterOps } from './commands'

const byId = (id: string) => ACCOUNTS.find((a) => a.id === id) as AccountDto
const split = (account: string, amount: string): SplitDto => ({
  id: `s-${account}`,
  account,
  value: amount,
  amount,
  memo: '',
  action: null,
  reconcile: { kind: 'not_reconciled' },
})
function entry(
  o: { status?: RowStatusDto; voided?: boolean; splits?: SplitDto[] } = {},
): RegisterEntryDto {
  return {
    transaction: {
      id: 't1',
      currency: 'c-eur',
      post_date: '2026-03-01',
      entered_at: '2026-03-01T10:00:00Z',
      number: null,
      description: 'REWE Markt',
      notes: null,
      splits: o.splits ?? [split('checking', '-12.50'), split('groceries', '12.50')],
      void: o.voided ? { reason: 'x', voided_at: '2026-03-02T10:00:00Z', originals: [] } : null,
    },
    amounts: [{ amount: '-12.50', commodity: 'c-eur' }],
    balance: '-12.50',
    status: o.status ?? 'not_reconciled',
    voided_amounts: [],
    security: null,
  }
}

function ops(): RegisterOps {
  return {
    canToggleSubaccounts: () => false,
    toggleSubaccounts: vi.fn(),
    oldestFirst: () => false,
    reverseOrder: vi.fn(),
    goToDate: vi.fn(),
    filterActive: () => false,
    clearFilters: vi.fn(),
    focusFilter: vi.fn(),
    remove: vi.fn(),
    openVoid: vi.fn(),
    unvoid: vi.fn(),
    setCleared: vi.fn(),
    goToOther: vi.fn(),
    status: (e) => e.status,
    editing: () => false,
    saveEntry: vi.fn(),
    discardEntry: vi.fn(),
    readOnly: () => false,
    expert: () => false,
    canSplit: () => false,
    split: vi.fn(),
    canRemoveSplitLine: () => false,
    removeSplitLine: vi.fn(),
    canEditFromFocus: () => true,
    edit: vi.fn(),
    duplicate: vi.fn(),
  }
}

function commands(o: {
  selected: RegisterEntryDto | null
  account?: string
  scope?: string[]
  ops?: RegisterOps
}): Map<string, Command> {
  const account = o.account ?? 'checking'
  const list = registerCommands({
    selected: () => o.selected,
    account: () => byId(account),
    scope: () => new Set(o.scope ?? [account]),
    ops: o.ops ?? ops(),
  })
  return new Map(list.map((c) => [c.id, c]))
}

describe('register commands', () => {
  it('FEAT-REGISTER-AC12: on a voided row, Void and Mark as cleared are unavailable with "Unvoid this transaction to edit it."; Unvoid is available', () => {
    const c = commands({ selected: entry({ voided: true }) })
    expect(c.get('transaction.void')?.available()).toBe(false)
    expect(c.get('transaction.unvoid')?.available()).toBe(true)
    expect(c.get('transaction.toggleCleared')?.available()).toBe(false)
    expect(c.get('transaction.toggleCleared')?.unavailableReason?.()).toBe(
      'register.explain.voided',
    )
    const plain = commands({ selected: entry() })
    expect(plain.get('transaction.void')?.available()).toBe(true)
    expect(plain.get('transaction.unvoid')?.available()).toBe(false)
  })

  it('toggleCleared is unavailable for categories, reconciled rows (with explanation) and multi-account rows', () => {
    expect(commands({ selected: entry() }).get('transaction.toggleCleared')?.available()).toBe(true)
    const category = commands({ selected: entry(), account: 'groceries' }).get(
      'transaction.toggleCleared',
    )
    expect(category?.available()).toBe(false)
    const reconciled = commands({ selected: entry({ status: 'reconciled' }) }).get(
      'transaction.toggleCleared',
    )
    expect(reconciled?.available()).toBe(false)
    expect(reconciled?.unavailableReason?.()).toBe('register.explain.reconciled')
    const both = commands({
      selected: entry({ splits: [split('checking', '-5'), split('savings', '5')] }),
      scope: ['checking', 'savings'],
    }).get('transaction.toggleCleared')
    expect(both?.available()).toBe(false)
    expect(both?.unavailableReason?.()).toBe('register.explain.several_accounts')
    expect(commands({ selected: null }).get('transaction.toggleCleared')?.available()).toBe(false)
  })

  it('toggleCleared switches its label and the state it sets', () => {
    const o = ops()
    const c = commands({ selected: entry({ status: 'cleared' }), ops: o })
    const cmd = c.get('transaction.toggleCleared') as Command
    expect(cmd.label).toBe('command.transaction.mark_not_cleared')
    void cmd.run()
    expect(o.setCleared).toHaveBeenCalledWith('checking', expect.anything(), false)
    expect(commands({ selected: entry() }).get('transaction.toggleCleared')?.label).toBe(
      'command.transaction.mark_cleared',
    )
  })

  it('goToOther passes the other accounts of the row', () => {
    const o = ops()
    const c = commands({
      selected: entry({
        splits: [split('checking', '-20'), split('groceries', '10'), split('salary', '10')],
      }),
      ops: o,
    })
    void c.get('transaction.goToOther')?.run()
    expect(o.goToOther).toHaveBeenCalledWith(expect.anything(), ['groceries', 'salary'])
  })
})

describe('register commands in the palette', () => {
  let restore: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    restore = stubLayout()
  })
  afterEach(() => {
    cleanup()
    restore()
  })

  it('FEAT-REGISTER-AC27: every command of this plan is in the palette with its shortcut', async () => {
    const row = entry()
    await mountShell({
      path: '/accounts/checking/transactions/t1',
      handlers: openBookHandlers({
        register_page: (r) => ({
          total: 1,
          matched: 1,
          offset: r.offset,
          rows: r.offset === 0 ? [row] : [],
        }),
        register_position_of: () => 0,
      }),
    })
    await settle()
    await userEvent.keyboard('{Control>}k{/Control}')
    await settle()
    const dialog = screen.getByRole('dialog', { name: 'Command palette' })
    const item = (id: string) => dialog.querySelector(`[data-palette-id="command:${id}"]`)
    for (const id of [
      'transaction.edit',
      'transaction.duplicate',
      'transaction.delete',
      'transaction.void',
      'transaction.toggleCleared',
      'transaction.goToOther',
      'register.filter',
      'register.goToDate',
      'register.reverseOrder',
    ]) {
      expect(item(id), id).not.toBeNull()
    }
    expect(item('transaction.delete')?.textContent).toContain('Delete')
    expect(item('transaction.edit')?.textContent).toContain('Enter')
    expect(item('transaction.toggleCleared')?.textContent).toContain('C')
    expect(item('transaction.goToOther')?.textContent).toContain('J')
    expect(item('register.filter')?.textContent).toContain('F')
    expect(item('transaction.unvoid')).toBeNull()
    expect(item('transaction.new')?.textContent).toContain('N')
    expect(item('transaction.save')).toBeNull()
  })

  it('FEAT-REGISTER-AC27: Save transaction and Discard changes are in the palette while editing', async () => {
    await mountShell({ path: '/accounts/checking', handlers: openBookHandlers() })
    await settle()
    const desc = within(screen.getByRole('group', { name: 'New transaction' })).getByRole(
      'combobox',
      { name: 'Description' },
    )
    await userEvent.click(desc)
    await userEvent.keyboard('Shop')
    await userEvent.keyboard('{Control>}k{/Control}')
    await settle()
    const dialog = screen.getByRole('dialog', { name: 'Command palette' })
    const item = (id: string) => dialog.querySelector(`[data-palette-id="command:${id}"]`)
    expect(item('transaction.save')?.textContent).toContain('Enter')
    expect(item('transaction.discardChanges')?.textContent).toContain('Esc')
    expect(item('transaction.split')).not.toBeNull()
  })

  it('FEAT-REGISTER-AC27: Remove line is in the palette once a split line had focus', async () => {
    await mountShell({ path: '/accounts/checking', handlers: openBookHandlers() })
    await settle()
    const entry = screen.getByRole('group', { name: 'New transaction' })
    await userEvent.click(within(entry).getByRole('combobox', { name: 'Description' }))
    await userEvent.keyboard('Shop')
    await userEvent.click(within(entry).getByRole('button', { name: 'Split' }))
    await settle()
    await userEvent.click(
      within(within(entry).getByRole('group', { name: 'Line 1' })).getByRole('combobox', {
        name: 'Category',
      }),
    )
    await userEvent.keyboard('{Control>}k{/Control}')
    await settle()
    const dialog = screen.getByRole('dialog', { name: 'Command palette' })
    expect(
      dialog.querySelector('[data-palette-id="command:transaction.removeSplitLine"]'),
    ).not.toBeNull()
  })
})

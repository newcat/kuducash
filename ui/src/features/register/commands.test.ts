import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { AccountDto, RegisterEntryDto, RowStatusDto, SplitDto } from '@/api/generated/types'
import type { Command } from '@/commands/registry'
import type { MockHandlers } from '@/api/mock'
import type { SaveEntryRequest } from '@/api/generated/types'
import { useRegisterFilters } from '@/stores/register-filters'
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
  bank_ref: null,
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
    lines: [],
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
    searchAll: vi.fn(),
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
    linesShown: () => false,
    toggleLines: vi.fn(),
    showAllSplits: () => true,
    toggleShowAllSplits: vi.fn(),
    showHistory: vi.fn(),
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

describe('history entry points of the register', () => {
  let restore: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    restore = stubLayout()
  })
  afterEach(() => {
    cleanup()
    restore()
  })

  it('transaction.history needs a selected row and passes it on', () => {
    const o = ops()
    expect(commands({ selected: null, ops: o }).get('transaction.history')?.available()).toBe(false)
    const row = entry()
    const c = commands({ selected: row, ops: o }).get('transaction.history')
    expect(c?.available()).toBe(true)
    void c?.run()
    expect(o.showHistory).toHaveBeenCalledWith(row)
  })

  async function openRegister() {
    const row = entry()
    const mounted = await mountShell({
      path: '/accounts/checking/transactions/t1',
      handlers: openBookHandlers({
        register_page: (r) => ({
          total: 1,
          matched: 1,
          offset: r.offset,
          rows: r.offset === 0 ? [row] : [],
        }),
        register_position_of: () => 0,
        history_item: () => ({
          state: { entity: 'transaction', state: row.transaction },
          deleted_at: null,
          entries: [],
          complete: true,
          more: false,
          deleted: [],
        }),
        history_floor: () => null,
      }),
    })
    await settle()
    return mounted
  }

  it('FEAT-HISTORY-AC2: Show history on a register row opens /history/transactions/<id>', async () => {
    const { router } = await openRegister()
    const row = within(screen.getByRole('grid')).getAllByRole('row')[1] as HTMLElement
    const cell = within(row).getAllByRole('gridcell')[1] as HTMLElement
    cell.dispatchEvent(
      new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: 5, clientY: 5 }),
    )
    await settle()
    await userEvent.click(screen.getByRole('menuitem', { name: 'Show history' }))
    await settle()
    expect(router.currentRoute.value.path).toBe('/history/transactions/t1')
  })

  it("FEAT-HISTORY-AC8: Show account history is in the register's overflow menu, after Edit account…", async () => {
    const { router } = await openRegister()
    await userEvent.click(screen.getByRole('button', { name: 'More actions' }))
    await settle()
    const labels = screen.getAllByRole('menuitem').map((m) => m.textContent.trim())
    expect(labels.indexOf('Show account history')).toBe(labels.indexOf('Edit account…') + 1)
    await userEvent.click(screen.getByRole('menuitem', { name: 'Show account history' }))
    await settle()
    expect(router.currentRoute.value.path).toBe('/history/accounts/checking')
  })

  it('FEAT-SEARCH-AC18: Search all accounts opens search with the register text and period, no account', async () => {
    const { router } = await openRegister()
    useRegisterFilters().set('checking', {
      ...useRegisterFilters().get('checking'),
      text: 'rewe',
      period: 'this_year',
    })
    await settle()
    await userEvent.click(screen.getByRole('button', { name: 'More actions' }))
    await settle()
    await userEvent.click(screen.getByRole('menuitem', { name: 'Search all accounts' }))
    await settle()
    const route = router.currentRoute.value
    expect(route.path).toBe('/search')
    expect(route.query).toEqual({ period: 'this_year' })
    expect(screen.getByRole('searchbox', { name: 'Search transactions' })).toHaveProperty(
      'value',
      'rewe',
    )
  })

  it('FEAT-SEARCH-AC18: Search all accounts carries a custom period', async () => {
    const { router } = await openRegister()
    useRegisterFilters().set('checking', {
      ...useRegisterFilters().get('checking'),
      text: 'rewe',
      period: 'custom',
      custom: { from: '2026-02-01', to: '2026-02-28' },
    })
    await settle()
    await userEvent.click(screen.getByRole('button', { name: 'More actions' }))
    await settle()
    await userEvent.click(screen.getByRole('menuitem', { name: 'Search all accounts' }))
    await settle()
    expect(router.currentRoute.value.path).toBe('/search')
    expect(router.currentRoute.value.query).toEqual({
      period: 'custom',
      from: '2026-02-01',
      to: '2026-02-28',
    })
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

  it("FEAT-REGISTER-AC27: Remove line isn't offered from this account's own memo line", async () => {
    await mountShell({ path: '/accounts/checking', handlers: openBookHandlers() })
    await settle()
    const entry = screen.getByRole('group', { name: 'New transaction' })
    await userEvent.click(within(entry).getByRole('combobox', { name: 'Description' }))
    await userEvent.keyboard('Shop')
    await userEvent.click(within(entry).getByRole('button', { name: 'Split' }))
    await settle()
    await userEvent.click(
      within(within(entry).getByRole('group', { name: 'Checking' })).getByLabelText('Memo'),
    )
    await userEvent.keyboard('{Control>}k{/Control}')
    await settle()
    const dialog = screen.getByRole('dialog', { name: 'Command palette' })
    expect(
      dialog.querySelector('[data-palette-id="command:transaction.removeSplitLine"]'),
    ).toBeNull()
  })

  /** A register with one row t1 (REWE Markt, 12.50 out) that can be edited and saved. */
  function editable(o: { voided?: boolean } = {}) {
    const saved: SaveEntryRequest[] = []
    const row = entry(o)
    const handlers: MockHandlers = openBookHandlers({
      list_accounts: (r) => ({
        total: ACCOUNTS.length + 1,
        offset: r.offset,
        rows: [...ACCOUNTS, { ...byId('savings'), id: 'sub', name: 'Sub', parent: 'checking' }],
      }),
      register_page: (r) => ({
        total: 1,
        matched: 1,
        offset: r.offset,
        rows: r.offset === 0 ? [row] : [],
      }),
      register_position_of: () => 0,
      entry_form: () => ({
        form: {
          transaction: 't1',
          account: 'checking',
          currency: null,
          sign: 'plain',
          post_date: '2026-03-01',
          number: null,
          description: 'REWE Markt',
          total: { value: '-12.50', amount: null },
          memo: '',
          notes: '',
          lines: [
            {
              split: 's-groceries',
              account: 'groceries',
              memo: '',
              portion: { value: '-12.50', amount: null },
            },
          ],
        },
        reconciled: false,
      }),
      save_entry: (r) => {
        saved.push(r)
        return {
          seq: saved.length,
          value: { transaction: row.transaction, reconciled_split_changed: false },
        }
      },
    })
    return { handlers, saved }
  }
  async function palette() {
    await userEvent.keyboard('{Control>}k{/Control}')
    await settle()
    const dialog = screen.getByRole('dialog', { name: 'Command palette' })
    const item = (id: string) => dialog.querySelector(`[data-palette-id="command:${id}"]`)
    return { dialog, item }
  }

  it('FEAT-REGISTER-AC27: every command of the Commands table is in the palette with its shortcut', async () => {
    // The editing commands (Save, Discard changes, Split, Remove line) have their own tests
    // above; Show history waits for FEAT-REGISTER's open question 1.
    const { handlers } = editable()
    await mountShell({ path: '/accounts/checking/transactions/t1', handlers })
    await settle()
    let p = await palette()
    const shortcuts: Record<string, string | null> = {
      'transaction.new': 'N',
      'transaction.edit': 'Enter',
      'transaction.duplicate': null,
      'transaction.delete': 'Delete',
      'transaction.void': null,
      'transaction.toggleCleared': 'C',
      'transaction.goToOther': 'J',
      'register.filter': 'F',
      'register.includeSubaccounts': null,
      'register.goToDate': null,
      'register.searchAll': null,
      'register.reverseOrder': null,
    }
    for (const [id, key] of Object.entries(shortcuts)) {
      expect(p.item(id), id).not.toBeNull()
      if (key !== null) expect(p.item(id)?.textContent, id).toContain(key)
    }
    await userEvent.keyboard('{Escape}')
    useRegisterFilters().set('checking', { ...useRegisterFilters().get('checking'), text: 'REWE' })
    await settle()
    p = await palette()
    expect(p.item('register.clearFilters')).not.toBeNull()
    cleanup()
    await mountShell({
      path: '/accounts/checking/transactions/t1',
      handlers: editable({ voided: true }).handlers,
    })
    await settle()
    p = await palette()
    expect(p.item('transaction.unvoid')).not.toBeNull()
  })

  it('FEAT-REGISTER-AC27: a whole entry, edit, discard and save can be done with the keyboard only', async () => {
    const { handlers, saved } = editable()
    await mountShell({ path: '/accounts/checking', handlers })
    await settle()
    ;(document.activeElement as HTMLElement | null)?.blur()
    // A new entry: N, the fields, Enter.
    await userEvent.keyboard('n')
    await settle()
    await userEvent.keyboard('Shop')
    await userEvent.tab()
    await userEvent.keyboard('Groceries')
    await userEvent.tab()
    await userEvent.keyboard('5{Enter}')
    await settle()
    expect(saved.map((r) => r.form.description)).toEqual(['Shop'])
    // On to the grid with Tab, and Enter edits its row.
    const grid = screen.getByRole('grid')
    for (let i = 0; i < 20 && !grid.contains(document.activeElement); i++) await userEvent.tab()
    expect(grid.contains(document.activeElement)).toBe(true)
    await userEvent.keyboard('{Enter}')
    await settle()
    const edit = () => screen.getByRole('group', { name: 'Edit transaction' })
    expect(edit().contains(document.activeElement)).toBe(true)
    // Esc discards and gives focus back to the grid …
    await userEvent.keyboard('{Control>}a{/Control}REWE City{Escape}')
    await settle()
    expect(screen.queryByRole('group', { name: 'Edit transaction' })).toBeNull()
    expect(grid.contains(document.activeElement)).toBe(true)
    // … where Enter edits again, and Enter saves.
    await userEvent.keyboard('{Enter}')
    await settle()
    await userEvent.keyboard('{Control>}a{/Control}REWE City{Enter}')
    await settle()
    expect(saved.map((r) => [r.form.transaction, r.form.description])).toEqual([
      [null, 'Shop'],
      ['t1', 'REWE City'],
    ])
    expect(grid.contains(document.activeElement)).toBe(true)
  })
})

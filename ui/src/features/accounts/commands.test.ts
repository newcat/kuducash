import type { SidebarBalancesDto } from '@/api/generated/types'
import { cleanup } from '@testing-library/vue'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { useCommandRegistry } from '@/commands/registry'
import { isSeparator } from '@/design-system/components/menu'
import { canReconcile } from '@/features/reconcile/present'
import { useTargetAccountDialog } from '@/features/import-bank/dialog'
import { handlers, list, VWCE } from '@/features/register/testing'
import { ACCOUNTS, mountShell, openBookHandlers, settle, stubLayout } from '@/test/shell'
import { treeMenuItems, type AccountOps } from './commands'

const byId = (id: string) => ACCOUNTS.find((a) => a.id === id)!
const fakeOps = () =>
  ({
    open: vi.fn(),
    add: vi.fn(),
    edit: vi.fn(),
    rename: vi.fn(),
    move: vi.fn(),
    merge: vi.fn(),
    setHidden: vi.fn(),
    remove: vi.fn(),
    toggleShowHidden: vi.fn(),
    startingBalances: vi.fn(),
    history: vi.fn(),
    reconcile: vi.fn(),
    importStatement: vi.fn(),
    addPrice: vi.fn(),
    needsPrice: () => false,
    statementEligible: (a) => ['bank', 'cash', 'credit_card', 'loan'].includes(a.kind),
    reconcilable: (a) =>
      canReconcile(a, {
        id: a.commodity,
        namespace: a.commodity === VWCE ? 'FUND' : 'CURRENCY',
        symbol: a.commodity === VWCE ? 'VWCE' : 'EUR',
        name: '',
        scale: 2,
        is_currency: a.commodity !== VWCE,
        isin: null,
        price_provider: null,
        provider_params: [],
      }),
  }) satisfies AccountOps

describe('account commands', () => {
  let restore: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    restore = stubLayout()
  })
  afterEach(() => {
    cleanup()
    restore()
  })

  it('context menu items are Open, Add sub-account…, Edit account…, Show account history, Reconcile…, Import statement…, Rename, Move to…, Merge into…, Hide, Delete account… in order', async () => {
    const { i18n } = await mountShell({ path: '/overview' })
    const t = (k: string) => i18n.global.t(k)
    const ops = fakeOps()
    const labels = (id: string) =>
      treeMenuItems(byId(id), ops, t)
        .filter((i) => !isSeparator(i))
        .map((i) => ('label' in i ? i.label : ''))
    expect(labels('checking')).toEqual([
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
    expect(labels('groceries')[1]).toBe('Add sub-category…')
    // FEAT-HISTORY-AC8: account.history on a category reads Show category history.
    expect(labels('groceries')[3]).toBe('Show category history')
    const history = treeMenuItems(byId('groceries'), ops, t).find(
      (i) => 'id' in i && i.id === 'account.history',
    )
    if (history && 'run' in history) history.run()
    expect(ops.history).toHaveBeenCalledWith('groceries')
    expect(labels('old')).toContain('Unhide')
    const merge = treeMenuItems(byId('checking'), ops, t).find(
      (i) => 'id' in i && i.id === 'account.merge',
    )
    if (merge && 'run' in merge) merge.run()
    expect(ops.merge).toHaveBeenCalledWith('checking')
  })

  it('account.newChild on a category reads "Add sub-category…"', async () => {
    const { router, i18n } = await mountShell({ path: '/accounts/groceries' })
    await settle()
    const cmd = useCommandRegistry().byId('account.newChild')
    expect(cmd?.available()).toBe(true)
    expect(i18n.global.t(cmd!.label)).toBe('Add sub-category…')
    await router.push('/accounts/checking')
    await settle()
    expect(i18n.global.t(cmd!.label)).toBe('Add sub-account…')
  })

  it('account.unhide is available only for hidden accounts', async () => {
    const { router } = await mountShell({ path: '/accounts/old' })
    await settle()
    const registry = useCommandRegistry()
    expect(registry.byId('account.unhide')?.available()).toBe(true)
    expect(registry.byId('account.hide')?.available()).toBe(false)
    await router.push('/accounts/checking')
    await settle()
    expect(registry.byId('account.unhide')?.available()).toBe(false)
    expect(registry.byId('account.hide')?.available()).toBe(true)
    await router.push('/overview')
    await settle()
    expect(registry.byId('account.hide')?.available()).toBe(false)
    expect(registry.byId('account.new')?.available()).toBe(true)
  })

  it("FEAT-RECONCILE-AC13: account.reconcile isn't offered for a category, a group, an Equity account or a security account, in the palette, the tree menu and the register menu", async () => {
    const { router, i18n } = await mountShell({
      path: '/accounts/checking',
      handlers: handlers(list([])),
    })
    await settle()
    const t = (k: string) => i18n.global.t(k)
    const cmd = useCommandRegistry().byId('account.reconcile')
    const offered: Record<string, boolean> = {}
    for (const id of ['checking', 'card', 'groceries', 'food', 'adjust', 'broker']) {
      await router.push(`/accounts/${id}`)
      await settle()
      offered[id] = cmd?.available() === true
    }
    expect(offered).toEqual({
      checking: true,
      card: true,
      groceries: false,
      food: false,
      adjust: false,
      broker: false,
    })
    const ops = fakeOps()
    const tree = (a: (typeof ACCOUNTS)[number]) =>
      treeMenuItems(a, ops, t).some((i) => 'id' in i && i.id === 'account.reconcile')
    const broker = {
      ...byId('checking'),
      id: 'broker',
      kind: 'investment' as const,
      commodity: VWCE,
    }
    expect([byId('groceries'), byId('food'), byId('adjust'), broker].map(tree)).toEqual([
      false,
      false,
      false,
      false,
    ])
    expect(tree(byId('card'))).toBe(true)
    const reconcile = treeMenuItems(byId('card'), ops, t).find(
      (i) => 'id' in i && i.id === 'account.reconcile',
    )
    if (reconcile && 'run' in reconcile) reconcile.run()
    expect(ops.reconcile).toHaveBeenCalledWith('card')
  })

  it("account.reconcile reads 'Continue reconciling' while a statement is pending", async () => {
    const accounts = ACCOUNTS.map((a) =>
      a.id === 'checking'
        ? { ...a, pending_statement: { date: '2026-11-30', ending_balance: '1407.50' } }
        : a,
    )
    const { router, i18n } = await mountShell({
      path: '/accounts/checking',
      handlers: openBookHandlers({
        list_accounts: (r) => ({ total: accounts.length, offset: r.offset, rows: accounts }),
      }),
    })
    await settle()
    const cmd = useCommandRegistry().byId('account.reconcile')
    expect(i18n.global.t(cmd!.label)).toBe('Continue reconciling')
    await router.push('/accounts/savings')
    await settle()
    expect(i18n.global.t(cmd!.label)).toBe('Reconcile…')
    expect(
      treeMenuItems(accounts[0]!, fakeOps(), (k) => i18n.global.t(k)).find(
        (i) => 'id' in i && i.id === 'account.reconcile',
      ),
    ).toMatchObject({ label: 'Continue reconciling' })
  })

  it('FEAT-PRICES-AC14: account.addPrice is offered only where the tree shows a missing or old price, and opens Add a price', async () => {
    const missing = (): SidebarBalancesDto => ({
      total: 1,
      offset: 0,
      rows: [
        {
          account: 'checking',
          value: {
            kind: 'valued',
            valuation: { status: 'missing', amount: null, prices_used: [] },
            holding: {
              quantity: { amount: '5.0000', commodity: VWCE },
              unit_price: null,
              price_date: null,
            },
          },
        },
      ],
      net_worth: {
        status: 'exact',
        known: { amount: '0', commodity: 'c-eur' },
        unconverted: [],
        prices_used: [],
      },
    })
    await mountShell({
      path: '/accounts/checking',
      handlers: openBookHandlers({ sidebar_balances: missing }),
    })
    await settle()
    const cmd = useCommandRegistry().byId('account.addPrice')!
    expect(cmd.available()).toBe(true)
    await cmd.run()
    await settle()
    expect(document.querySelector('[role="dialog"]')?.textContent).toContain('Add a price')
    cleanup()
    await mountShell({ path: '/accounts/savings' })
    await settle()
    expect(useCommandRegistry().byId('account.addPrice')!.available()).toBe(false)
  })

  it('account.reconcile opens the statement dialog for the account', async () => {
    await mountShell({ path: '/accounts/checking' })
    await settle()
    await useCommandRegistry().byId('account.reconcile')?.run()
    await settle()
    expect(document.querySelector('[role="dialog"]')?.textContent).toContain('Reconcile Checking')
  })

  it('FEAT-IMPORT-BANK-AC1: import statement opens the view of the Checking register', async () => {
    const { router } = await mountShell({ path: '/accounts/checking' })
    await settle()
    const cmd = useCommandRegistry().byId('account.importStatement')
    expect(cmd?.available()).toBe(true)
    await cmd?.run()
    await settle()
    expect(router.currentRoute.value.fullPath).toBe('/accounts/checking/import')
    expect(router.currentRoute.value.name).toBe('account-import')
  })

  it('FEAT-IMPORT-BANK-AC1: unavailable for categories and investment accounts, with the reason', async () => {
    const accounts = [
      ...ACCOUNTS,
      { ...byId('checking'), id: 'broker', name: 'Broker', kind: 'investment' as const },
    ]
    const { router, i18n } = await mountShell({
      path: '/accounts/checking',
      handlers: openBookHandlers({
        list_accounts: (r) => ({ total: accounts.length, offset: r.offset, rows: accounts }),
      }),
    })
    await settle()
    const cmd = useCommandRegistry().byId('account.importStatement')!
    for (const id of ['groceries', 'food', 'broker']) {
      await router.push(`/accounts/${id}`)
      await settle()
      expect(cmd.available(), id).toBe(false)
      expect(i18n.global.t(cmd.unavailableReason!()!), id).toBe(
        'Statements can be imported only into bank, cash, card and loan accounts in a currency.',
      )
    }
    await router.push('/accounts/checking')
    await settle()
    expect(cmd.unavailableReason!()).toBeNull()
  })

  it('palette_without_register_asks_for_the_account', async () => {
    const { router } = await mountShell({ path: '/overview' })
    await settle()
    const cmd = useCommandRegistry().byId('account.importStatement')!
    expect(cmd.available()).toBe(true)
    await cmd.run()
    await settle()
    const dialog = document.querySelector('[role="dialog"]')
    expect(dialog?.textContent).toContain('Import a statement')
    expect(router.currentRoute.value.path).toBe('/overview')
  })

  it('FEAT-IMPORT-BANK-AC35: Import a statement uses the open eligible account, otherwise asks', async () => {
    const { router } = await mountShell({ path: '/overview' })
    await settle()
    const cmd = useCommandRegistry().byId('import.statement')!
    expect(cmd.shortcut).toBe('G I')
    const dialog = () => document.querySelector('[role="dialog"]')
    for (const path of ['/overview', '/accounts/groceries']) {
      await router.push(path)
      await settle()
      expect(cmd.available(), path).toBe(true)
      await cmd.run()
      await settle()
      expect(dialog()?.textContent, path).toContain('Import a statement')
      expect(router.currentRoute.value.path).toBe(path)
      useTargetAccountDialog().close()
      await settle()
    }
    await router.push('/accounts/checking')
    await settle()
    await cmd.run()
    await settle()
    expect(router.currentRoute.value.fullPath).toBe('/accounts/checking/import')
  })
})

import { cleanup } from '@testing-library/vue'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { useCommandRegistry } from '@/commands/registry'
import { isSeparator } from '@/design-system/components/menu'
import { ACCOUNTS, mountShell, settle, stubLayout } from '@/test/shell'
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

  it('context menu items are Open, Add sub-account…, Edit account…, Show account history, Rename, Move to…, Merge into…, Hide, Delete account… in order', async () => {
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
})

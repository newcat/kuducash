import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { CreatedSecurityDto, SecurityUsageDto } from '@/api/generated/types'
import type { MockHandlers } from '@/api/mock'
import { rank } from '@/commands/palette/match'
import type { Command } from '@/commands/registry'
import { resetToasts, useToast } from '@/design-system/components/toast'
import { createKuduCashI18n } from '@/i18n'
import { useConnectionStore } from '@/stores/connection'
import type { useShellStore } from '@/stores/shell'
import { failWith } from '@/test/book'
import { setClock, settle } from '@/test/dom'
import { mountComponent } from '@/test/mount'
import { securitiesCommands, securityCommands } from './commands'
import { useSecurityDialogs } from './dialog'
import SecurityDialogHost from './SecurityDialogHost.vue'
import { account, commodity, EURO, securityHandlers, VWCE } from './testing'

beforeEach(() => {
  setClock(new Date(2026, 11, 23, 12, 0))
})
afterEach(() => {
  cleanup()
  resetToasts()
  localStorage.clear()
  vi.useRealTimers()
})

const NEW = commodity({ id: 'c-new', symbol: 'IE00B4L5Y983', name: 'New fund' })
const NEW_ACCOUNT = account('a-new', 'New fund', { kind: 'investment', commodity: NEW.id })
const unused: SecurityUsageDto = { accounts: [], prices: 0 }
const usage = (u: Partial<SecurityUsageDto>): MockHandlers => ({
  security_usage: () => ({ ...unused, ...u }),
})

async function open(over: MockHandlers = {}, path = '/overview') {
  return await mountComponent(SecurityDialogHost, {
    path,
    handlers: securityHandlers({
      security_usage: () => unused,
      delete_commodity: () => ({ value: null, seq: 1 }),
      peek_undo: () => null,
      peek_redo: () => null,
      undo: () => ({}) as never,
      ...over,
    }),
  })
}
type Mounted = Awaited<ReturnType<typeof open>>

const requests = (m: Mounted, name: string) =>
  m.client.calls.filter((c) => c.name === name).map((c) => c.request)
const path = (m: Mounted) => m.router.currentRoute.value.path
const toast = () => useToast().toasts.value.at(-1)
const dialog = () => screen.getByRole('dialog')
async function click(el: Element) {
  await userEvent.click(el)
  await settle()
}
async function remove(id = VWCE.id) {
  useSecurityDialogs().openDelete(id)
  await settle()
}
const confirm = () => click(within(dialog()).getByRole('button', { name: 'Delete security' }))

async function add(created: CreatedSecurityDto) {
  const m = await open({ create_security: () => ({ value: created, seq: 1 }) })
  useSecurityDialogs().openAdd()
  await settle()
  await userEvent.type(within(dialog()).getByLabelText('Name'), 'New fund')
  await userEvent.type(within(dialog()).getByLabelText('ISIN'), 'IE00B4L5Y983')
  await click(within(dialog()).getByRole('button', { name: 'Add security' }))
  return m
}

describe('adding', () => {
  it("opens the new security's page and says so, with Open account", async () => {
    const m = await add({ security: NEW, account: NEW_ACCOUNT })
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(path(m)).toBe('/prices/c-new')
    expect(toast()?.text).toBe('Added New fund')
    expect(toast()?.action?.label).toBe('Open account')
    await toast()?.action?.run()
    await settle()
    expect(path(m)).toBe('/accounts/a-new')
  })

  it('offers no action when no account was created', async () => {
    const m = await add({ security: NEW, account: null })
    expect(path(m)).toBe('/prices/c-new')
    expect(toast()?.text).toBe('Added New fund')
    expect(toast()?.action).toBeUndefined()
  })
})

describe('editing', () => {
  it('opens the form with the security, and closes it on Cancel', async () => {
    await open()
    useSecurityDialogs().openEdit(VWCE.id)
    await settle()
    expect(within(dialog()).getByLabelText<HTMLInputElement>('Name').value).toBe(VWCE.name)
    await click(within(dialog()).getByRole('button', { name: 'Cancel' }))
    expect(screen.queryByRole('dialog')).toBeNull()
  })
})

describe('deleting', () => {
  it('FEAT-COMMODITIES-AC15: lists the accounts that use it and deletes nothing', async () => {
    const m = await open(
      usage({
        accounts: [{ account: 'a-vwce', balance: { amount: '12.375', commodity: VWCE.id } }],
      }),
    )
    await remove()
    expect(requests(m, 'security_usage')).toEqual([{ id: VWCE.id, today: '2026-12-23' }])
    expect(
      within(dialog()).getByText("VWCE can't be deleted, because these accounts use it:"),
    ).toBeTruthy()
    const link = within(dialog()).getByRole('link', { name: 'My broker › All-World' })
    expect(link.getAttribute('href')).toBe('/accounts/a-vwce')
    expect(within(dialog()).queryByRole('button', { name: 'Delete security' })).toBeNull()
    // The footer's button and the dialog's own close button share the name.
    const [close] = within(dialog()).getAllByRole('button', { name: 'Close' })
    await click(close!)
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(requests(m, 'delete_commodity')).toEqual([])
  })

  it('FEAT-COMMODITIES-AC16: asks with the number of prices and deletes that many', async () => {
    const m = await open(usage({ prices: 24 }), `/prices/${VWCE.id}`)
    await remove()
    screen.getByRole('dialog', { name: 'Delete VWCE and its 24 prices?' })
    expect(requests(m, 'delete_commodity')).toEqual([])
    await confirm()
    expect(requests(m, 'delete_commodity')).toEqual([{ id: VWCE.id, prices: 24 }])
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(path(m)).toBe('/securities')
    expect(toast()?.text).toBe(`Deleted ${VWCE.name}`)
  })

  it('names a single price without a number', async () => {
    await open(usage({ prices: 1 }))
    await remove()
    screen.getByRole('dialog', { name: 'Delete VWCE and its price?' })
  })

  it('FEAT-COMMODITIES-AC16: asks again when the number of prices changed', async () => {
    let asked = 0
    const m = await open({
      ...usage({ prices: 24 }),
      delete_commodity: () =>
        ++asked === 1
          ? failWith('security.price_count_changed', { count: '25' })()
          : { value: null, seq: 1 },
    })
    await remove()
    await confirm()
    screen.getByRole('dialog', { name: 'Delete VWCE and its 25 prices?' })
    expect(within(dialog()).getByText(/is now 25, so nothing was deleted/)).toBeTruthy()
    expect(toast()).toBeUndefined()
    await confirm()
    expect(requests(m, 'delete_commodity').at(-1)).toEqual({ id: VWCE.id, prices: 25 })
    expect(screen.queryByRole('dialog')).toBeNull()
  })

  it('deletes at once when nothing uses it, and Undo undoes', async () => {
    const m = await open()
    await remove()
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(requests(m, 'delete_commodity')).toEqual([{ id: VWCE.id, prices: 0 }])
    expect(useSecurityDialogs().open).toBeNull()
    expect(path(m)).toBe('/overview')
    expect(toast()?.text).toBe(`Deleted ${VWCE.name}`)
    expect(toast()?.action?.label).toBe('Undo')
    await toast()?.action?.run()
    await settle()
    expect(requests(m, 'undo')).toHaveLength(1)
  })

  it("leaves the security's page before anything is refreshed", async () => {
    const seen: string[] = []
    const mounted: Mounted[] = []
    const m = await open(
      {
        list_commodities: () => {
          if (mounted[0]) seen.push(path(mounted[0]))
          return { total: 2, offset: 0, rows: [EURO, VWCE] }
        },
      },
      `/prices/${VWCE.id}`,
    )
    mounted.push(m)
    await remove()
    expect(seen).toEqual(['/securities'])
  })

  it('shows the accounts when the security came into use after the confirmation', async () => {
    let asked = 0
    await open({
      security_usage: () =>
        ++asked === 1
          ? { accounts: [], prices: 24 }
          : {
              accounts: [{ account: 'a-vwce', balance: { amount: '1', commodity: VWCE.id } }],
              prices: 24,
            },
      delete_commodity: failWith('app.commodity_in_use'),
    })
    await remove()
    await confirm()
    expect(asked).toBe(2)
    expect(
      within(dialog()).getByText("VWCE can't be deleted, because these accounts use it:"),
    ).toBeTruthy()
  })

  it('never asks for the usage of a currency', async () => {
    const m = await open()
    await remove(EURO.id)
    expect(requests(m, 'security_usage')).toEqual([])
    expect(screen.queryByRole('dialog')).toBeNull()
  })
})

describe('commands', () => {
  const shell = { state: { kind: 'open' } } as unknown as ReturnType<typeof useShellStore>
  const all = (m: Mounted): Command[] => [
    ...securitiesCommands({ router: m.router, shell }),
    ...securityCommands({
      context: 'view:securities',
      current: () => VWCE.id,
      readOnly: () => useConnectionStore().readOnly,
    }),
  ]

  it('are not available to change a read-only book', async () => {
    const commands = all(await open())
    const available = () => commands.filter((c) => c.available()).map((c) => c.id)
    const changing = ['security.add', 'security.edit', 'security.delete']
    expect(available()).toEqual(expect.arrayContaining(changing))
    useConnectionStore().rewriting = true
    expect(available()).toEqual(['securities.open'])
  })

  it('act on the current security, and need one', async () => {
    await open()
    let current: string | null = null
    const commands = securityCommands({
      context: 'view:price-list',
      current: () => current,
      readOnly: () => false,
    })
    expect(commands.map((c) => [c.id, c.context, c.available()])).toEqual([
      ['security.edit', 'view:price-list', false],
      ['security.delete', 'view:price-list', false],
    ])
    current = VWCE.id
    void commands[0]?.run()
    expect(useSecurityDialogs().open).toEqual({ kind: 'edit', id: VWCE.id })
    void commands[1]?.run()
    expect(useSecurityDialogs().open).toEqual({ kind: 'delete', id: VWCE.id })
  })

  it.each(['etf', 'ticker', 'crypto'])('the palette finds them by "%s"', async (query) => {
    const i18n = createKuduCashI18n('en')
    const t = (key: string) => i18n.global.t(key)
    const candidates = all(await open()).map((c) => ({
      id: c.id,
      label: t(c.label),
      synonyms: (c.synonyms ?? []).map(t),
    }))
    const found = rank(query, candidates).map((c) => c.id)
    expect(found).toEqual(expect.arrayContaining(['securities.open', 'security.add']))
  })
})

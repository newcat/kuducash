import { cleanup, fireEvent, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { MockHandlers } from '@/api/mock'
import { useCommandRegistry } from '@/commands/registry'
import { resetToasts } from '@/design-system/components/toast'
import { usePriceDialog } from '@/features/prices/dialog'
import { useConnectionStore } from '@/stores/connection'
import { failWith } from '@/test/book'
import { setClock, settle, stubLayout } from '@/test/dom'
import { mountComponent } from '@/test/mount'
import { useSecurityDialogs } from './dialog'
import SecuritiesView from './SecuritiesView.vue'
import SecurityDialogHost from './SecurityDialogHost.vue'
import {
  ACME,
  lastPrice,
  OLDF,
  securitiesPage,
  securityHandlers,
  securityRow,
  VWCE,
} from './testing'

let restore: () => void = () => undefined
beforeEach(() => {
  setClock(new Date(2026, 11, 23, 12, 0))
  restore = stubLayout()
})
afterEach(() => {
  cleanup()
  restore()
  resetToasts()
  localStorage.clear()
  vi.useRealTimers()
})

// Scales that show the spec's quantities: whole shares, and thousandths.
const SHARES = { ...ACME, scale: 0 }
const FUND = { ...VWCE, scale: 3 }

const ROWS = [
  securityRow(ACME, { quantity: '40' }),
  securityRow(VWCE, { quantity: '12.375', last: lastPrice(VWCE, '2026-12-23', '98.41', 0) }),
  securityRow(OLDF, {
    held: false,
    quantity: '0',
    last: lastPrice(OLDF, '2025-11-18', '12.1', 400, true),
  }),
]

async function open(over: MockHandlers = {}) {
  return await mountComponent(SecuritiesView, {
    path: '/securities',
    handlers: securityHandlers({ securities_page: securitiesPage(ROWS), ...over }, [
      FUND,
      SHARES,
      OLDF,
    ]),
  })
}

const grid = () => screen.getByRole('grid')
const bodyRows = () => within(grid()).getAllByRole('row').slice(1)
const press = async (keys: string) => {
  await userEvent.keyboard(keys)
  await settle()
}
/** Focuses the list and arrows down to the body row at `index` (headings are rows too). */
async function arrowTo(index: number) {
  grid().focus()
  await press('{ArrowDown}'.repeat(index))
}

describe('Securities', () => {
  it('FEAT-COMMODITIES-AC1: lists what is held by name, then what is not', async () => {
    const m = await open()
    expect(m.client.calls.find((c) => c.name === 'securities_page')?.request).toMatchObject({
      date: '2026-12-23',
      language: 'en',
      offset: 0,
    })
    const texts = bodyRows().map((r) => r.textContent.replace(/\s+/g, ' '))
    expect(texts.map((t) => t.match(/You own|Not held|Acme Corp|Vanguard|Old Fund/)?.[0])).toEqual([
      'You own',
      'Acme Corp',
      'Vanguard',
      'Not held',
      'Old Fund',
    ])
    expect(texts[1]).toContain('40 ACME')
    expect(texts[1]).toContain('No price yet')
    expect(texts[2]).toContain('VWCE · IE00BK5BQT80')
    expect(texts[2]).toContain('12.375 VWCE')
    expect(texts[2]).toContain('1 VWCE = 98.41 EUR')
    expect(texts[4]).toContain('400 days old')
  })

  it('says "No account" for a security without one', async () => {
    await open({ securities_page: securitiesPage([securityRow(ACME, { accounts: 0 })]) })
    expect(bodyRows()[1]?.textContent).toContain('No account')
  })

  it('FEAT-COMMODITIES-AC2: an empty list offers Add security', async () => {
    await open({ securities_page: securitiesPage([]) })
    expect(screen.queryByRole('grid')).toBeNull()
    const empty = screen
      .getByText('No securities yet. Add a fund, stock or other investment to track what you own.')
      .closest('section')!
    await userEvent.click(within(empty).getByRole('button', { name: 'Add security' }))
    expect(useSecurityDialogs().open).toEqual({ kind: 'add' })
  })

  it('a failed load says so and tries again', async () => {
    let fail = true
    await open({
      securities_page: (r) => (fail ? failWith('app.not_found')() : securitiesPage(ROWS)(r)),
    })
    expect(screen.getByText("The securities couldn't be loaded.")).toBeTruthy()
    fail = false
    await userEvent.click(screen.getByRole('button', { name: 'Try again' }))
    await settle()
    expect(grid()).toBeTruthy()
  })

  it('FEAT-COMMODITIES-AC20: opens a security with the arrows and Enter', async () => {
    const m = await open()
    await arrowTo(2)
    await press('{Enter}')
    expect(m.router.currentRoute.value.path).toBe('/prices/c-vwce')
  })

  it('opens a security on a click', async () => {
    const m = await open()
    await userEvent.click(within(grid()).getByText('Acme Corp'))
    await settle()
    expect(m.router.currentRoute.value.path).toBe('/prices/c-acme')
  })

  it("FEAT-COMMODITIES-AC20: the row's action menu works from the keyboard", async () => {
    const m = await open()
    const trigger = screen.getByRole('button', { name: 'Actions for Vanguard FTSE All-World' })
    trigger.focus()
    await press('{Enter}')
    expect(screen.getAllByRole('menuitem').map((i) => i.textContent)).toEqual([
      'Edit security…',
      'Add a price…',
      'Delete security…',
    ])
    await press('{ArrowDown}{Enter}')
    expect(usePriceDialog().request).toMatchObject({ commodity: VWCE.id })
    expect(m.router.currentRoute.value.path).toBe('/securities')
  })

  it('registers Edit and Delete for the selected row', async () => {
    await open()
    const registry = useCommandRegistry()
    expect(registry.byId('security.edit')?.available()).toBe(false)
    await arrowTo(1)
    expect(registry.byId('security.edit')?.available()).toBe(true)
    await registry.byId('security.delete')?.run()
    expect(useSecurityDialogs().open).toEqual({ kind: 'delete', id: ACME.id })
  })

  const menu = () => screen.queryAllByRole('menuitem')
  async function rightClick(el: Element) {
    await fireEvent.contextMenu(el, { button: 2 })
    await settle()
  }

  it.each([
    ['a group heading', () => within(grid()).getByText('Not held')],
    ['the header', () => within(grid()).getByRole('columnheader', { name: 'Name' })],
    ['the empty space of the list', () => grid()],
  ])('a right-click on %s opens no menu for the selected security', async (_, target) => {
    await open()
    await arrowTo(1)
    await rightClick(target())
    expect(menu()).toEqual([])
  })

  it("a right-click on a security's cell opens that security's menu", async () => {
    await open()
    await arrowTo(1)
    await rightClick(within(grid()).getByText('Old Fund'))
    await userEvent.click(screen.getByRole('menuitem', { name: 'Delete security…' }))
    expect(useSecurityDialogs().open).toEqual({ kind: 'delete', id: OLDF.id })
  })

  it("FEAT-COMMODITIES-AC20: Shift+F10 opens the selected security's menu", async () => {
    await open()
    await arrowTo(1)
    await press('{Shift>}{F10}{/Shift}')
    expect(menu()).toHaveLength(3)
  })

  it('disables changes in a read-only book', async () => {
    await open()
    useConnectionStore().rewriting = true
    await settle()
    expect(screen.getByRole<HTMLButtonElement>('button', { name: 'Add security' }).disabled).toBe(
      true,
    )
    await userEvent.click(screen.getByRole('button', { name: 'Actions for Acme Corp' }))
    for (const item of screen.getAllByRole('menuitem'))
      expect(item.getAttribute('aria-disabled')).toBe('true')
  })
})

describe('focus after deleting from the list', () => {
  /** The view and the dialog host, over a list that loses what is deleted. */
  async function openWithDialogs(rows = ROWS) {
    let left = rows
    const handlers = securityHandlers(
      {
        securities_page: (r) => securitiesPage(left)(r),
        security_usage: () => ({ accounts: [], prices: 0 }),
        delete_commodity: ({ id }) => {
          left = left.filter((row) => row.price.commodity !== id)
          return { value: null, seq: 1 }
        },
        peek_undo: () => null,
        peek_redo: () => null,
      },
      [VWCE, ACME, OLDF],
    )
    return await mountComponent(
      {
        components: { SecuritiesView, SecurityDialogHost },
        template: '<SecuritiesView /><SecurityDialogHost />',
      },
      { path: '/securities', handlers },
    )
  }
  async function deleteFromMenu(name: string) {
    screen.getByRole('button', { name: `Actions for ${name}` }).focus()
    await press('{Enter}')
    await press('{End}{Enter}')
  }

  it('FEAT-COMMODITIES-AC20: goes back to the list', async () => {
    await openWithDialogs()
    await deleteFromMenu('Acme Corp')
    expect(screen.queryByText('Acme Corp')).toBeNull()
    expect(document.activeElement).toBe(grid())
  })

  it('FEAT-COMMODITIES-AC20: goes to the heading when the list becomes empty', async () => {
    await openWithDialogs([securityRow(ACME)])
    await deleteFromMenu('Acme Corp')
    expect(screen.queryByRole('grid')).toBeNull()
    expect(document.activeElement).toBe(screen.getByRole('heading', { name: 'Securities' }))
  })
})

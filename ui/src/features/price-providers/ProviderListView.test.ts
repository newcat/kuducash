import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { openBookHandlers } from '@/test/book'
import { settle, stubLayout } from '@/test/dom'
import { expectNoAxeViolations } from '@/test/axe'
import { mountComponent } from '@/test/mount'
import type { PriceProviderRowDto } from '@/api/generated/types'
import { resetToasts, useToast } from '@/design-system/components/toast'
import ProviderListView from './ProviderListView.vue'
import { row } from './testing'

let restore: () => void = () => undefined
beforeEach(() => {
  restore = stubLayout()
})
afterEach(() => {
  cleanup()
  restore()
  resetToasts()
})

const PATH = '/settings/price-providers'

async function open(rows: PriceProviderRowDto[], over = {}) {
  return await mountComponent(ProviderListView, {
    path: PATH,
    handlers: openBookHandlers({
      list_price_providers: () => rows,
      delete_price_provider: () => ({}),
      ...over,
    }),
  })
}
const grid = () => screen.getByRole('grid')

describe('Price provider list', () => {
  it('FEAT-PRICE-PROVIDERS-AC1: with no providers, the empty state offers Add provider and the guide', async () => {
    await open([])
    expect(screen.getByText('You have no price providers yet')).toBeTruthy()
    expect(screen.getAllByRole('button', { name: 'Add provider' }).length).toBeGreaterThan(0)
    expect(screen.getAllByRole('link', { name: 'How to write a provider' }).length).toBeGreaterThan(
      0,
    )
  })

  it('FEAT-PRICE-PROVIDERS-AC1: a new provider is listed as Not used and Approved on this device', async () => {
    await open([row({ securities: 0, currencies: 0, approved: true })])
    const cells = within(within(grid()).getAllByRole('row')[1] as HTMLElement)
      .getAllByRole('gridcell')
      .map((c) => c.textContent.trim())
    expect(cells.slice(0, 4)).toEqual([
      'My bank',
      'api.mybank.example, cdn.mybank.example',
      'Not used',
      'Approved on this device',
    ])
  })

  it('a provider that needs approval shows the triangle-alert icon', async () => {
    await open([row({ approved: false })])
    const status = within(grid()).getByText('Needs your approval')
    expect(status.parentElement?.querySelector('svg.lucide-triangle-alert')).not.toBeNull()
  })

  it('an unreadable list shows an error with Retry', async () => {
    await open([], {
      list_price_providers: () => {
        throw new Error('boom')
      },
    })
    expect(screen.getByText("Couldn't load your price providers.")).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Try again' })).toBeTruthy()
  })

  it('FEAT-PRICE-PROVIDERS-AC5: confirming the delete calls delete_price_provider once', async () => {
    const m = await open([row()])
    await userEvent.click(screen.getByRole('button', { name: 'Actions for My bank' }))
    await userEvent.click(await screen.findByRole('menuitem', { name: 'Delete…' }))
    const dialog = await screen.findByRole('alertdialog', {
      name: 'Delete the provider "My bank"?',
    })
    expect(within(dialog).getByText(/3 securities use it\. Their prices stay\./)).toBeTruthy()
    await userEvent.click(within(dialog).getByRole('button', { name: 'Delete provider' }))
    await settle()
    expect(m.client.calls.filter((c) => c.name === 'delete_price_provider')).toEqual([
      { name: 'delete_price_provider', request: { id: 'pp-bank' } },
    ])
    expect(screen.queryByRole('alertdialog')).toBeNull()
  })

  it('FEAT-PRICE-PROVIDERS-AC5: cancelling the delete calls nothing', async () => {
    const m = await open([row()])
    await userEvent.click(screen.getByRole('button', { name: 'Actions for My bank' }))
    await userEvent.click(await screen.findByRole('menuitem', { name: 'Delete…' }))
    const dialog = await screen.findByRole('alertdialog')
    await userEvent.click(within(dialog).getByRole('button', { name: 'Cancel' }))
    await settle()
    expect(m.client.calls.some((c) => c.name === 'delete_price_provider')).toBe(false)
    expect(screen.queryByRole('alertdialog')).toBeNull()
  })

  it('a failed delete says why and keeps the provider', async () => {
    await open([row()], {
      delete_price_provider: () => {
        throw Object.assign(new Error('x'), { code: 'provider.not_found', params: {} })
      },
    })
    await userEvent.click(screen.getByRole('button', { name: 'Actions for My bank' }))
    await userEvent.click(await screen.findByRole('menuitem', { name: 'Delete…' }))
    const dialog = await screen.findByRole('alertdialog')
    await userEvent.click(within(dialog).getByRole('button', { name: 'Delete provider' }))
    await settle()
    expect(useToast().toasts.value.at(-1)?.text).toMatch(/no longer exists/)
    expect(screen.queryByRole('alertdialog')).toBeNull()
    expect(screen.getByRole('grid')).toBeTruthy()
  })

  it('FEAT-PRICE-PROVIDERS-AC15: Enter on a row opens its editor', async () => {
    const m = await open([row()])
    await userEvent.click(within(grid()).getAllByRole('gridcell')[0] as HTMLElement)
    await userEvent.keyboard('{Enter}')
    await settle()
    expect(m.router.currentRoute.value.path).toBe('/settings/price-providers/pp-bank')
  })

  it('FEAT-PRICE-PROVIDERS-AC15: the list, its actions and the dialog are named for assistive technology', async () => {
    await open([row()])
    expect(screen.getByRole('grid', { name: 'Price providers' })).toBeTruthy()
    expect(screen.getByRole('heading', { name: 'Price providers' })).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Actions for My bank' })).toBeTruthy()
  })

  it('FEAT-PRICE-PROVIDERS-AC15: axe finds no violations in the list, the empty state and the delete dialog', async () => {
    const full = await open([row(), row({ id: 'pp-2', name: 'Other', approved: false })])
    await expectNoAxeViolations(full.container)
    await userEvent.click(screen.getAllByRole('button', { name: /^Actions for/ })[0] as HTMLElement)
    await userEvent.click(await screen.findByRole('menuitem', { name: 'Delete…' }))
    await expectNoAxeViolations(await screen.findByRole('alertdialog'))
    cleanup()
    const empty = await open([])
    await expectNoAxeViolations(empty.container)
  })
})

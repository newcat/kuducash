import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { getActivePinia } from 'pinia'
import { afterEach, describe, expect, it } from 'vitest'
import { KuduCashError } from '@/api/errors'
import type { CommodityDto, PriceProviderDto } from '@/api/generated/types'
import type { MockHandlers } from '@/api/mock'
import { resetToasts, useToast } from '@/design-system/components/toast'
import { useDraftsStore } from '@/stores/drafts'
import { openBookHandlers } from '@/test/book'
import { settle } from '@/test/dom'
import { expectNoAxeViolations } from '@/test/axe'
import { mountComponent } from '@/test/mount'
import ProviderEditorView from './ProviderEditorView.vue'
import { provider } from './testing'

afterEach(() => {
  cleanup()
  resetToasts()
})

const EUR_COMMODITY: CommodityDto = {
  id: 'c-eur',
  namespace: 'CURRENCY',
  symbol: 'EUR',
  name: 'Euro',
  scale: 2,
  is_currency: true,
  isin: null,
  price_provider: null,
  provider_params: [],
}
const VWCE_COMMODITY: CommodityDto = {
  ...EUR_COMMODITY,
  id: 'c-vwce',
  namespace: 'XETRA',
  symbol: 'VWCE',
  name: 'Vanguard FTSE All-World',
  scale: 3,
  is_currency: false,
  price_provider: 'pp-bank',
}
const NEW = '/settings/price-providers/new'
const saved = (id = 'pp-new'): PriceProviderDto => provider({ id, name: 'My bank' })

async function open(path: string, over: MockHandlers = {}) {
  return await mountComponent(ProviderEditorView, {
    path,
    handlers: openBookHandlers({
      get_price_provider: () => provider(),
      // VWCE uses "My bank", so its test run has a security to start from.
      list_commodities: () => ({ total: 2, offset: 0, rows: [EUR_COMMODITY, VWCE_COMMODITY] }),
      price_update_row: () => ({
        commodity: 'c-vwce',
        group: 'security',
        held: true,
        quantity: '1',
        has_provider_reference: true,
        currency: 'c-eur',
        last: null,
        value: null,
      }),
      test_price_provider: () => ({
        outcome: { kind: 'script_error', message: 'The bank answered 401', line: 1 },
        log: '',
        requests: [],
      }),
      create_price_provider: () => saved(),
      update_price_provider: (r) => provider({ ...r.draft, id: r.id }),
      approve_price_provider: () => provider({ approved: true }),
      delete_price_provider: () => ({}),
      ...over,
    }),
  })
}
const field = (name: string) => screen.getByRole<HTMLTextAreaElement>('textbox', { name })
const runButton = () => screen.getByRole<HTMLButtonElement>('button', { name: 'Run test' })

async function fillNew() {
  await userEvent.type(field('Name'), 'My bank')
  await userEvent.type(field('Allowed hosts'), 'api.mybank.example')
}

describe('Provider editor', () => {
  it('a new provider starts from the template, with no hosts', async () => {
    await open(NEW)
    expect(field('Script').value).toContain('function fetch')
    expect(field('Allowed hosts').value).toBe('')
    expect(screen.getByRole('heading', { level: 1, name: 'New provider' })).toBeTruthy()
  })

  it('FEAT-PRICE-PROVIDERS-AC1: saving a new provider creates it and opens it', async () => {
    const m = await open(NEW)
    await fillNew()
    await userEvent.click(screen.getByRole('button', { name: 'Save' }))
    await settle()
    const call = m.client.calls.find((c) => c.name === 'create_price_provider')
    expect(call?.request).toMatchObject({
      name: 'My bank',
      allowed_hosts: ['api.mybank.example'],
    })
    expect(m.router.currentRoute.value.path).toBe('/settings/price-providers/pp-new')
    expect(useDraftsStore().count).toBe(0)
  })

  it('FEAT-PRICE-PROVIDERS-AC3: a syntax error blocks saving and says where', async () => {
    const m = await open(NEW, {
      create_price_provider: () => {
        throw new KuduCashError('price_provider.syntax', { line: '12', message: "expected 'end'" })
      },
    })
    await fillNew()
    await userEvent.click(screen.getByRole('button', { name: 'Save' }))
    await settle()
    expect(screen.getByText("Line 12: expected 'end'")).toBeTruthy()
    expect(m.router.currentRoute.value.path).toBe(NEW)
    expect(document.querySelector('.k-textarea__number[data-highlighted]')?.textContent).toBe('12')
  })

  it('a host the core refuses is shown on its line', async () => {
    await open(NEW, {
      create_price_provider: () => {
        throw new KuduCashError('price_provider.invalid_host', { index: '1' })
      },
    })
    await userEvent.type(field('Name'), 'My bank')
    await userEvent.type(field('Allowed hosts'), 'a.example{Enter}{Enter}https://b')
    await userEvent.click(screen.getByRole('button', { name: 'Save' }))
    await settle()
    expect(screen.getByText(/^Line 3: /)).toBeTruthy()
  })

  it('a taken name is shown at the name', async () => {
    await open(NEW, {
      create_price_provider: () => {
        throw new KuduCashError('price_provider.duplicate_name')
      },
    })
    await fillNew()
    await userEvent.click(screen.getByRole('button', { name: 'Save' }))
    await settle()
    expect(screen.getByText(/Another provider already has this name/)).toBeTruthy()
  })

  it('saving an existing provider updates it and clears the draft', async () => {
    const m = await open('/settings/price-providers/pp-bank')
    await userEvent.type(field('Name'), '!')
    expect(useDraftsStore().count).toBe(1)
    await userEvent.click(screen.getByRole('button', { name: 'Save' }))
    await settle()
    expect(m.client.calls.find((c) => c.name === 'update_price_provider')?.request).toMatchObject({
      id: 'pp-bank',
      draft: { name: 'My bank!' },
    })
    expect(useDraftsStore().count).toBe(0)
    expect(useToast().toasts.value.at(-1)?.text).toContain('Saved the provider')
  })

  it('Discard changes goes back to the saved provider', async () => {
    await open('/settings/price-providers/pp-bank')
    await userEvent.type(field('Name'), '!')
    await userEvent.click(screen.getByRole('button', { name: 'Discard changes' }))
    expect(field('Name').value).toBe('My bank')
    expect(useDraftsStore().count).toBe(0)
  })

  it('FEAT-PRICE-PROVIDERS-AC23: the parent above the title leads back to the list', async () => {
    await open(NEW)
    const header = screen.getByRole('heading', { level: 1 }).closest('header') as HTMLElement
    const link = within(header).getByRole('link', { name: 'Price providers' })
    expect(link.getAttribute('href')).toBe('/settings/price-providers')
  })

  it('FEAT-PRICE-PROVIDERS-AC23: Discard changes sits with Save in the header', async () => {
    await open('/settings/price-providers/pp-bank')
    await settle()
    const header = screen.getByRole('button', { name: 'Save' }).closest('header') as HTMLElement
    expect(within(header).queryByRole('button', { name: 'Discard changes' })).toBeNull()
    await userEvent.type(field('Name'), '!')
    expect(within(header).getByRole('button', { name: 'Discard changes' })).toBeTruthy()
  })

  it('the hosts hint says they are required', async () => {
    await open(NEW)
    expect(screen.getByText(/^Required\. One host per line/)).toBeTruthy()
  })

  it('an unknown provider shows "no longer exists" with a way back', async () => {
    await open('/settings/price-providers/gone', {
      get_price_provider: () => {
        throw new KuduCashError('provider.not_found')
      },
    })
    expect(screen.getByText('This provider no longer exists')).toBeTruthy()
    expect(screen.getByRole('link', { name: 'Back to price providers' })).toBeTruthy()
  })

  it('FEAT-PRICE-PROVIDERS-AC4: an unapproved provider shows the banner; approving enables Run test', async () => {
    let current = provider({ approved: false })
    const m = await open('/settings/price-providers/pp-bank', {
      get_price_provider: () => current,
      approve_price_provider: () => (current = { ...current, approved: true }),
    })
    expect(screen.getByText(/This provider was written or changed somewhere else/)).toBeTruthy()
    expect(runButton().disabled).toBe(true)
    expect(screen.getByText('Approve this provider to run it.')).toBeTruthy()
    await userEvent.click(screen.getByRole('button', { name: 'Approve' }))
    await settle()
    expect(m.client.calls.filter((c) => c.name === 'approve_price_provider')).toHaveLength(1)
    expect(screen.queryByText(/This provider was written or changed somewhere else/)).toBeNull()
    expect(runButton().disabled).toBe(false)
  })

  it('FEAT-PRICE-PROVIDERS-AC4: with unsaved edits, Approve is disabled and says why', async () => {
    await open('/settings/price-providers/pp-bank', {
      get_price_provider: () => provider({ approved: false }),
    })
    await userEvent.type(field('Name'), '!')
    const approve = screen.getByRole<HTMLButtonElement>('button', { name: 'Approve' })
    expect(approve.disabled).toBe(true)
    expect(screen.getByText('Save or discard your changes first.')).toBeTruthy()
  })

  it('a new provider is not held back by approval: only a security to test with is missing', async () => {
    await open(NEW)
    expect(runButton().disabled).toBe(true)
    expect(screen.queryByText('Approve this provider to run it.')).toBeNull()
    expect(screen.getByText('Choose a security or currency to test with.')).toBeTruthy()
  })

  it('FEAT-PRICE-PROVIDERS-AC19: unsaved changes come back without asking', async () => {
    const first = await open(NEW)
    await userEvent.type(field('Name'), 'My bank')
    const pinia = getActivePinia()!
    first.unmount()
    expect(useDraftsStore(pinia).get(NEW)?.data).toMatchObject({ name: 'My bank' })
    await mountComponent(ProviderEditorView, {
      path: NEW,
      pinia,
      handlers: openBookHandlers(),
    })
    expect(field('Name').value).toBe('My bank')
    expect(screen.queryByRole('alertdialog')).toBeNull()
    expect(screen.queryByRole('dialog')).toBeNull()
  })

  it('FEAT-PRICE-PROVIDERS-AC15: Mod+S saves and Mod+Enter runs the test', async () => {
    const m = await open('/settings/price-providers/pp-bank')
    const tests = () => m.client.calls.filter((c) => c.name === 'test_price_provider')
    await userEvent.click(field('Name'))
    await userEvent.type(field('Name'), '!')
    await userEvent.keyboard('{Control>}{Enter}{/Control}')
    await settle()
    expect(tests()).toHaveLength(1)
    expect(tests()[0]?.request).toMatchObject({ provider_id: 'pp-bank', commodity_id: 'c-vwce' })
    await userEvent.keyboard('{Control>}s{/Control}')
    await settle()
    expect(m.client.calls.filter((c) => c.name === 'update_price_provider')).toHaveLength(1)
  })

  it('FEAT-PRICE-PROVIDERS-AC3: a script error of a test run highlights its line, until the script changes', async () => {
    await open('/settings/price-providers/pp-bank')
    await userEvent.click(runButton())
    await settle()
    expect(screen.getByText('Line 1: The bank answered 401')).toBeTruthy()
    const lit = () => document.querySelector('.k-textarea__number[data-highlighted]')?.textContent
    expect(lit()).toBe('1')
    await userEvent.type(field('Script'), 'x')
    expect(lit()).toBeUndefined()
  })

  it('FEAT-PRICE-PROVIDERS-AC15: every control has a name and the fields are reachable by Tab', async () => {
    await open(NEW)
    for (const name of ['Name', 'Allowed hosts', 'Script']) expect(field(name)).toBeTruthy()
    await userEvent.click(field('Name'))
    await userEvent.tab()
    expect(document.activeElement).toBe(field('Allowed hosts'))
    await userEvent.tab()
    expect(document.activeElement).toBe(field('Script'))
    await userEvent.keyboard('{Escape}{Tab}')
    expect(document.activeElement).toBe(
      screen.getByRole('combobox', { name: 'Security or currency' }),
    )
    expect(screen.getByRole('button', { name: 'Save' })).toBeTruthy()
  })

  it('Delete provider in the menu asks, then goes back to the list', async () => {
    const m = await open('/settings/price-providers/pp-bank')
    await userEvent.click(screen.getByRole('button', { name: 'More actions' }))
    await userEvent.click(await screen.findByRole('menuitem', { name: 'Delete provider' }))
    const dialog = await screen.findByRole('alertdialog')
    await userEvent.click(within(dialog).getByRole('button', { name: 'Delete provider' }))
    await settle()
    expect(m.client.calls.some((c) => c.name === 'delete_price_provider')).toBe(true)
    expect(m.router.currentRoute.value.path).toBe('/settings/price-providers')
  })
})

describe('Provider editor accessibility', () => {
  it('FEAT-PRICE-PROVIDERS-AC15: axe finds no violations in a new provider, an unapproved one and one with errors', async () => {
    const m = await open(NEW)
    await expectNoAxeViolations(m.container)
    cleanup()
    const dirty = await open('/settings/price-providers/pp-bank', {
      get_price_provider: () => provider({ approved: false }),
    })
    await expectNoAxeViolations(dirty.container)
    await userEvent.type(field('Name'), '!')
    await expectNoAxeViolations(dirty.container)
    cleanup()
    const bad = await open(NEW, {
      create_price_provider: () => {
        throw new KuduCashError('price_provider.syntax', { line: '3', message: "expected 'end'" })
      },
    })
    await fillNew()
    await userEvent.click(screen.getByRole('button', { name: 'Save' }))
    await settle()
    await expectNoAxeViolations(bad.container)
  })
})

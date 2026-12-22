import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { KuduCashError } from '@/api/errors'
import type { MockHandlers } from '@/api/mock'
import type { PriceLookupDto, TestRunDto } from '@/api/generated/types'
import { expectNoAxeViolations } from '@/test/axe'
import { EUR } from '@/test/book'
import { settle, stubLayout } from '@/test/dom'
import { mountComponent } from '@/test/mount'
import { BANK_ROW, provider } from '../price-providers/testing'
import PriceListView from './PriceListView.vue'
import { NO_LOOKUP, VWCE, pricesBook } from './testing'

vi.mock('@/api/queries', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/api/queries')>()),
  localToday: () => '2026-12-21',
}))

let restore: () => void = () => undefined
beforeEach(() => {
  localStorage.clear()
  restore = stubLayout()
})
afterEach(() => {
  cleanup()
  restore()
})

const WITH_PROVIDERS: PriceLookupDto = { ...NO_LOOKUP, any_providers: true }
const fetched: TestRunDto = {
  outcome: { kind: 'fetched', price: '98.412', currency: 'EUR', date: '2026-12-21', warnings: [] },
  log: '',
  requests: [],
}

/** The price list of VWCE, with the lookup the core would return now. */
async function open(initial: PriceLookupDto = WITH_PROVIDERS, over: MockHandlers = {}) {
  let lookup = initial
  const book = pricesBook({
    over: {
      price_list: (r) => ({ total: 0, offset: r.offset, rows: [], lookup }),
      price_update_row: () => ({
        commodity: VWCE,
        group: 'security',
        held: true,
        quantity: '1',
        has_provider_reference: false,
        currency: EUR,
        last: null,
        value: null,
      }),
      list_price_providers: () => [BANK_ROW],
      get_price_provider: () => provider({ approved: true }),
      test_price_provider: () => fetched,
      set_price_lookup: (r) => {
        lookup = {
          ...lookup,
          provider: r.provider_id,
          provider_name: r.provider_id === null ? null : 'My bank',
          isin: r.isin,
          params: r.params,
        }
        return { seq: 30, value: { ...COMMODITY, isin: r.isin } }
      },
      ...over,
    },
  })
  const m = await mountComponent(PriceListView, {
    path: `/prices/${VWCE}`,
    handlers: book.handlers,
  })
  await settle()
  return m
}
const COMMODITY = {
  id: VWCE,
  namespace: 'XETRA',
  symbol: 'VWCE',
  name: 'Vanguard FTSE All-World',
  scale: 3,
  is_currency: false,
  isin: null,
  price_provider: null,
  provider_params: [],
}
const section = () => screen.getByRole('region', { name: 'Online price' })
const dialog = () => screen.getByRole('dialog')
const calls = (m: Awaited<ReturnType<typeof open>>, name: string) =>
  m.client.calls.filter((c) => c.name === name)
async function openDialog() {
  await userEvent.click(within(section()).getByRole('button', { name: 'Edit…' }))
  await settle()
}
async function chooseProvider(name: string) {
  await userEvent.click(within(dialog()).getByRole('combobox', { name: 'Provider' }))
  await settle()
  await userEvent.click(screen.getByRole('option', { name }))
  await settle()
}
const textbox = (name: string) => within(dialog()).getByRole<HTMLInputElement>('textbox', { name })

describe('Online price section', () => {
  it('shows "No provider" while none is set', async () => {
    await open()
    expect(within(section()).getByText('No provider')).toBeTruthy()
  })

  it('FEAT-PRICE-PROVIDERS-AC5: a deleted provider is shown as "Provider deleted"', async () => {
    await open({ ...WITH_PROVIDERS, provider_deleted: true })
    expect(within(section()).getByText('Provider deleted')).toBeTruthy()
  })

  it('with no providers in the book it points to adding one', async () => {
    await open(NO_LOOKUP)
    expect(
      within(section()).getByText('Prices for VWCE can be fetched with a price provider.'),
    ).toBeTruthy()
    const link = within(section()).getByRole('link', { name: 'Add a provider' })
    expect(link.getAttribute('href')).toBe('/settings/price-providers')
    expect(within(section()).queryByRole('button', { name: 'Edit…' })).toBeNull()
  })

  it('shows the provider, ISIN and parameters of the lookup', async () => {
    await open({
      ...WITH_PROVIDERS,
      provider: 'pp-bank',
      provider_name: 'My bank',
      isin: 'IE00BK5BQT80',
      params: [{ key: 'fund_id', value: '12345' }],
    })
    const s = within(section())
    expect(s.getByText('My bank')).toBeTruthy()
    expect(s.getByText('IE00BK5BQT80')).toBeTruthy()
    expect(s.getByText('fund_id: 12345')).toBeTruthy()
  })
})

describe('Edit online price dialog', () => {
  it('FEAT-PRICE-PROVIDERS-AC6: set provider, ISIN and param', async () => {
    const m = await open()
    await openDialog()
    await chooseProvider('My bank')
    await userEvent.type(textbox('ISIN'), 'IE00BK5BQT80')
    await userEvent.click(within(dialog()).getByRole('button', { name: 'Add parameter' }))
    await userEvent.type(textbox('Parameter 1 name'), 'fund_id')
    await userEvent.type(textbox('Parameter 1 value'), '12345')
    await userEvent.click(within(dialog()).getByRole('button', { name: 'Save' }))
    await settle()
    expect(calls(m, 'set_price_lookup')).toHaveLength(1)
    expect(calls(m, 'set_price_lookup')[0]?.request).toEqual({
      commodity_id: VWCE,
      provider_id: 'pp-bank',
      isin: 'IE00BK5BQT80',
      params: [{ key: 'fund_id', value: '12345' }],
    })
    expect(screen.queryByRole('dialog')).toBeNull()
    const s = within(section())
    expect(s.getByText('My bank')).toBeTruthy()
    expect(s.getByText('IE00BK5BQT80')).toBeTruthy()
    expect(s.getByText('fund_id: 12345')).toBeTruthy()
  })

  it('FEAT-PRICE-PROVIDERS-AC6: an invalid ISIN is said inline and keeps the dialog open', async () => {
    await open(WITH_PROVIDERS, {
      set_price_lookup: () => {
        throw new KuduCashError('price_lookup.invalid_isin')
      },
    })
    await openDialog()
    await userEvent.type(textbox('ISIN'), 'IE00BK5BQT81')
    await userEvent.click(within(dialog()).getByRole('button', { name: 'Save' }))
    await settle()
    expect(
      within(dialog()).getByText(/That isn't a valid ISIN\. An ISIN has 12 characters/),
    ).toBeTruthy()
    expect(textbox('ISIN').getAttribute('aria-invalid')).toBe('true')
  })

  it('a rejected parameter is marked on its own row', async () => {
    await open(WITH_PROVIDERS, {
      set_price_lookup: () => {
        throw new KuduCashError('price_lookup.invalid_param_value', { index: '1' })
      },
    })
    await openDialog()
    for (const n of ['1', '2']) {
      await userEvent.click(within(dialog()).getByRole('button', { name: 'Add parameter' }))
      await userEvent.type(textbox(`Parameter ${n} name`), `k${n}`)
      await userEvent.type(textbox(`Parameter ${n} value`), 'v')
    }
    await userEvent.click(within(dialog()).getByRole('button', { name: 'Save' }))
    await settle()
    expect(textbox('Parameter 1 value').getAttribute('aria-invalid')).toBeNull()
    expect(textbox('Parameter 2 value').getAttribute('aria-invalid')).toBe('true')
  })

  it('a malformed parameter blocks Save before asking the core', async () => {
    const m = await open()
    await openDialog()
    await userEvent.click(within(dialog()).getByRole('button', { name: 'Add parameter' }))
    await userEvent.type(textbox('Parameter 1 name'), 'Fund ID')
    await userEvent.type(textbox('Parameter 1 value'), '1')
    await userEvent.click(within(dialog()).getByRole('button', { name: 'Save' }))
    await settle()
    expect(calls(m, 'set_price_lookup')).toHaveLength(0)
    expect(within(dialog()).getByText(/lower-case letters, digits or underscores/)).toBeTruthy()
  })

  it('FEAT-PRICE-PROVIDERS-AC15: parameter columns have visible headings', async () => {
    await open()
    await openDialog()
    expect(within(dialog()).queryByText('Value')).toBeNull()
    await userEvent.click(within(dialog()).getByRole('button', { name: 'Add parameter' }))
    expect(within(dialog()).getByText('Name')).toBeTruthy()
    expect(within(dialog()).getByText('Value')).toBeTruthy()
  })

  it('a parameter row can be removed', async () => {
    await open()
    await openDialog()
    await userEvent.click(within(dialog()).getByRole('button', { name: 'Add parameter' }))
    await userEvent.click(within(dialog()).getByRole('button', { name: 'Remove parameter 1' }))
    expect(within(dialog()).queryByRole('textbox', { name: 'Parameter 1 name' })).toBeNull()
  })

  it('Test runs the provider as saved, with the ISIN and parameters as typed', async () => {
    const m = await open()
    await openDialog()
    expect(within(dialog()).getByRole<HTMLButtonElement>('button', { name: 'Test' }).disabled).toBe(
      true,
    )
    await chooseProvider('My bank')
    await userEvent.type(textbox('ISIN'), 'IE00BK5BQT80')
    await userEvent.click(within(dialog()).getByRole('button', { name: 'Add parameter' }))
    await userEvent.type(textbox('Parameter 1 name'), 'fund_id')
    await userEvent.type(textbox('Parameter 1 value'), '12345')
    await userEvent.click(within(dialog()).getByRole('button', { name: 'Test' }))
    await settle()
    expect(calls(m, 'test_price_provider')[0]?.request).toMatchObject({
      provider_id: 'pp-bank',
      source: 'function fetch(req)\nend\n',
      allowed_hosts: ['api.mybank.example'],
      commodity_id: VWCE,
      isin: 'IE00BK5BQT80',
      params: [{ key: 'fund_id', value: '12345' }],
      currency_id: EUR,
      date: '2026-12-21',
    })
    expect(within(dialog()).getByText('1 VWCE = 98.412 EUR on Dec 21, 2026')).toBeTruthy()
    expect(calls(m, 'set_price_lookup')).toHaveLength(0)
  })

  it('FEAT-PRICE-PROVIDERS-AC6: Test is off, and says why, when there is no other currency', async () => {
    const m = await open(
      { ...WITH_PROVIDERS, provider: BANK_ROW.id, provider_name: BANK_ROW.name },
      {
        // The row currency comes out as the commodity itself.
        price_update_row: () => ({
          commodity: VWCE,
          group: 'currency',
          held: true,
          quantity: '1',
          has_provider_reference: true,
          currency: VWCE,
          last: null,
          value: null,
        }),
      },
    )
    await userEvent.click(within(section()).getByRole('button', { name: 'Edit…' }))
    await settle()
    const button = within(dialog()).getByRole<HTMLButtonElement>('button', { name: 'Test' })
    expect(button.disabled).toBe(true)
    expect(
      within(dialog()).getByText('This book has no other currency to price VWCE in.'),
    ).toBeTruthy()
    expect(calls(m, 'test_price_provider')).toHaveLength(0)
  })

  it('a provider that needs approval says so when tested', async () => {
    await open(WITH_PROVIDERS, {
      test_price_provider: () => ({
        outcome: { kind: 'needs_approval' },
        log: '',
        requests: [],
      }),
    })
    await openDialog()
    await chooseProvider('My bank')
    await userEvent.click(within(dialog()).getByRole('button', { name: 'Test' }))
    await settle()
    expect(within(dialog()).getByText('Approve this provider to run it.')).toBeTruthy()
  })

  it('FEAT-PRICE-PROVIDERS-AC15: online price dialog axe', async () => {
    await open()
    await openDialog()
    await expectNoAxeViolations(dialog())
    await chooseProvider('My bank')
    await userEvent.click(within(dialog()).getByRole('button', { name: 'Add parameter' }))
    await userEvent.click(within(dialog()).getByRole('button', { name: 'Test' }))
    await settle()
    await expectNoAxeViolations(dialog())
  })

  it('FEAT-PRICE-PROVIDERS-AC15: the section has no axe violations', async () => {
    const m = await open()
    await expectNoAxeViolations(m.container)
  })
})

import { cleanup, screen, within } from '@testing-library/vue'
import { createPinia, setActivePinia } from 'pinia'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it, vi } from 'vitest'
import type { CommodityDto, TestRunDto } from '@/api/generated/types'
import { KuduCashError } from '@/api/errors'
import type { MockHandlers } from '@/api/mock'
import { EUR, openBookHandlers } from '@/test/book'
import { settle } from '@/test/dom'
import { expectNoAxeViolations } from '@/test/axe'
import { mountComponent } from '@/test/mount'
import { usePrefsStore } from '@/stores/prefs'
import TestRunPanel from './TestRunPanel.vue'

vi.mock('@/api/queries', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/api/queries')>()),
  localToday: () => '2026-12-21',
}))

afterEach(() => {
  cleanup()
  localStorage.clear()
})

const VWCE = 'c-vwce'
const commodities: CommodityDto[] = [
  {
    id: EUR,
    namespace: 'CURRENCY',
    symbol: 'EUR',
    name: 'Euro',
    scale: 2,
    is_currency: true,
    isin: null,
    price_provider: null,
    provider_params: [],
  },
  {
    id: VWCE,
    namespace: 'XETRA',
    symbol: 'VWCE',
    name: 'Vanguard FTSE All-World',
    scale: 3,
    is_currency: false,
    isin: 'IE00BK5BQT80',
    price_provider: 'pp-bank',
    provider_params: [{ key: 'fund_id', value: '12345' }],
  },
]
const fetched: TestRunDto = {
  outcome: { kind: 'fetched', price: '98.412', currency: 'EUR', date: '2026-12-21', warnings: [] },
  log: 'hello',
  requests: [
    { method: 'GET', host: 'api.mybank.example', path: '/funds/12345', status: 200, millis: 400 },
  ],
}

async function open(over: MockHandlers = {}, props: Record<string, unknown> = {}) {
  // en-GB formats give the dates of the spec's examples ("21 Dec 2026").
  const pinia = createPinia()
  setActivePinia(pinia)
  usePrefsStore(pinia).set('formats', 'en-GB')
  return await mountComponent(TestRunPanel, {
    pinia,
    props: {
      providerId: 'pp-bank',
      source: 'function fetch() end -- unsaved',
      hosts: ['api.mybank.example'],
      canRun: true,
      ...props,
    },
    handlers: openBookHandlers({
      list_commodities: () => ({ total: 2, offset: 0, rows: commodities }),
      price_update_row: () => ({
        commodity: VWCE,
        group: 'security',
        held: true,
        quantity: '1',
        has_provider_reference: true,
        currency: EUR,
        last: null,
        value: null,
      }),
      test_price_provider: () => fetched,
      ...over,
    }),
  })
}
const runButton = () => screen.getByRole<HTMLButtonElement>('button', { name: 'Run test' })
const callsOf = (m: Awaited<ReturnType<typeof open>>, name: string) =>
  m.client.calls.filter((c) => c.name === name)
async function run() {
  await settle()
  await userEvent.click(runButton())
  await settle()
}

describe('Test run panel', () => {
  it('FEAT-PRICE-PROVIDERS-AC2: run test shows result, log, requests', async () => {
    const m = await open()
    await run()
    const [call] = callsOf(m, 'test_price_provider')
    expect(call?.request).toMatchObject({
      provider_id: 'pp-bank',
      source: 'function fetch() end -- unsaved',
      allowed_hosts: ['api.mybank.example'],
      commodity_id: VWCE,
      isin: 'IE00BK5BQT80',
      params: [{ key: 'fund_id', value: '12345' }],
      currency_id: EUR,
      date: '2026-12-21',
    })
    expect(screen.getByText('1 VWCE = 98.412 EUR on 21 Dec 2026')).toBeTruthy()
    expect(screen.getByText('hello')).toBeTruthy()
    expect(screen.getByText('Shown only here. Not saved.')).toBeTruthy()
    expect(screen.getByText('GET api.mybank.example/funds/12345 → 200, 0.4 s')).toBeTruthy()
    expect(callsOf(m, 'update_price_provider')).toHaveLength(0)
    expect(callsOf(m, 'save_fetched_prices')).toHaveLength(0)
  })

  it('warnings of a fetched price are listed', async () => {
    await open({
      test_price_provider: () => ({
        ...fetched,
        outcome: {
          kind: 'fetched',
          price: '98.412',
          currency: 'EUR',
          date: '2026-12-10',
          warnings: [{ kind: 'price_is_old', date: '2026-12-10' }],
        },
      }),
    })
    await run()
    expect(screen.getByText('This price is from 10 Dec 2026.')).toBeTruthy()
  })

  it('FEAT-PRICE-PROVIDERS-AC3: script error highlights line 7', async () => {
    const m = await open({
      test_price_provider: () => ({
        outcome: { kind: 'script_error', message: 'The bank answered 401', line: 7 },
        log: '',
        requests: [],
      }),
    })
    await run()
    expect(screen.getByText('Line 7: The bank answered 401')).toBeTruthy()
    expect(m.emitted().highlight).toEqual([[null], [7]])
  })

  it('FEAT-PRICE-PROVIDERS-AC24: the outcome of a run is scrolled into view', async () => {
    const scroll = vi.spyOn(Element.prototype, 'scrollIntoView').mockImplementation(() => undefined)
    await open()
    await run()
    expect(scroll).toHaveBeenCalledWith({ block: 'nearest' })
    const target = scroll.mock.contexts.at(-1) as Element
    expect(target.textContent).toContain('1 VWCE = 98.412 EUR on 21 Dec 2026')
    scroll.mockRestore()
  })

  it('a new run clears the highlight first', async () => {
    const m = await open()
    await run()
    expect(m.emitted().highlight).toEqual([[null], [null]])
  })

  it('FEAT-PRICE-PROVIDERS-AC18: Stop cancels with the same run_id', async () => {
    const m = await open({ test_price_provider: () => new Promise<TestRunDto>(() => undefined) })
    await run()
    const started = callsOf(m, 'test_price_provider')[0]?.request as { run_id: string }
    expect(runButton().disabled).toBe(true)
    await userEvent.click(screen.getByRole('button', { name: 'Stop' }))
    await settle()
    const [cancel] = callsOf(m, 'cancel_price_run')
    expect(cancel?.request).toEqual({ run_id: started.run_id })
    expect(screen.queryByRole('button', { name: 'Stop' })).toBeNull()
    expect(runButton().disabled).toBe(false)
  })

  it('a cancelled run drops its answer silently; the next run uses a fresh id', async () => {
    let first = true
    const m = await open({
      test_price_provider: () => {
        if (first) {
          first = false
          throw new KuduCashError('price_run.cancelled')
        }
        return fetched
      },
    })
    await run()
    expect(screen.queryByRole('alert')).toBeNull()
    expect(screen.queryByText('The fetch was cancelled.')).toBeNull()
    await userEvent.click(runButton())
    await settle()
    const [a, b] = callsOf(m, 'test_price_provider').map(
      (c) => (c.request as { run_id: string }).run_id,
    )
    expect(a).not.toBe(b)
    expect(screen.getByText('1 VWCE = 98.412 EUR on 21 Dec 2026')).toBeTruthy()
  })

  it('another failure of the call is said in plain words', async () => {
    await open({
      test_price_provider: () => {
        throw new KuduCashError('api.timeout')
      },
    })
    await run()
    expect(screen.getByText('The server stopped waiting for this price. Try again.')).toBeTruthy()
  })

  it('a run that cannot start says why and has no Run button enabled', async () => {
    await open({}, { canRun: false })
    await settle()
    expect(runButton().disabled).toBe(true)
    expect(screen.getByText('Approve this provider to run it.')).toBeTruthy()
  })

  it('no commodity yet: asks to choose one', async () => {
    await open({}, { providerId: null })
    await settle()
    expect(runButton().disabled).toBe(true)
    expect(screen.getByText('Choose a security or currency to test with.')).toBeTruthy()
    expect(
      within(screen.getByRole('region', { name: 'Test run' })).getAllByRole('combobox'),
    ).toHaveLength(2)
  })
})

describe('Test run panel: a currency is never priced in itself', () => {
  const USD = 'c-usd'
  const usd: CommodityDto = {
    ...(commodities[0] as CommodityDto),
    id: USD,
    symbol: 'USD',
    name: 'US Dollar',
  }
  /** The default currency has no row, so "Price in" falls back to the book's default: itself. */
  const eurAttached = [{ ...(commodities[0] as CommodityDto), price_provider: 'pp-bank' }]
  const noRow = () => {
    throw new KuduCashError('price.not_found')
  }
  const priceIn = () => screen.getByRole<HTMLInputElement>('combobox', { name: 'Price in' })

  it('FEAT-PRICE-PROVIDERS-AC2: the only currency of the book: empty "Price in", and why', async () => {
    const m = await open({
      list_commodities: () => ({ total: 1, offset: 0, rows: eurAttached }),
      price_update_row: noRow,
    })
    await settle()
    expect(priceIn().value).toBe('')
    expect(runButton().disabled).toBe(true)
    expect(screen.getByText('This book has no other currency to price EUR in.')).toBeTruthy()
    expect(callsOf(m, 'test_price_provider')).toHaveLength(0)
  })

  it('FEAT-PRICE-PROVIDERS-AC2: with another currency, asks to choose it', async () => {
    await open({
      list_commodities: () => ({ total: 2, offset: 0, rows: [...eurAttached, usd] }),
      price_update_row: noRow,
    })
    await settle()
    expect(priceIn().value).toBe('')
    expect(screen.getByText('Choose the currency for the price.')).toBeTruthy()
  })
})

describe('Test run panel accessibility', () => {
  it('FEAT-PRICE-PROVIDERS-AC15: axe finds no violations idle, blocked and with a result', async () => {
    const idle = await open()
    await settle()
    await expectNoAxeViolations(idle.container)
    cleanup()
    const blocked = await open({}, { canRun: false })
    await settle()
    await expectNoAxeViolations(blocked.container)
    cleanup()
    const done = await open()
    await run()
    await expectNoAxeViolations(done.container)
  })
})

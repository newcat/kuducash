import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { KuduCashError } from '@/api/errors'
import type { MockHandlers } from '@/api/mock'
import type {
  CommodityDto,
  PriceOutcomeDto,
  PriceUpdateRowDto,
  SaveFetchedDto,
} from '@/api/generated/types'
import { resetToasts } from '@/design-system/components/toast'
import { announcement } from '@/shell/announce'
import { expectNoAxeViolations } from '@/test/axe'
import { PREFS_KEY } from '@/stores/prefs'
import { useConnectionStore } from '@/stores/connection'
import { mountComponent } from '@/test/mount'
import { useSecurityDialogs } from '../securities/dialog'
import UpdatePricesView from './UpdatePricesView.vue'
import { EUR, failWith, mountShell, settle, stubLayout } from '@/test/shell'
import { OLDF, USD, VWCE, ACME, COMMODITIES, ac1Rows, pricesBook, price, money } from './testing'

// A frozen Date would make Vue skip bubbling listeners; the view's "today" is replaced instead.
vi.mock('@/api/queries', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/api/queries')>()),
  localToday: () => '2026-12-09',
}))

let restore: () => void = () => undefined
beforeEach(() => {
  resetToasts()
  localStorage.clear()
  restore = stubLayout()
})
afterEach(() => {
  cleanup()
  restore()
})

const field = (symbol: string, currency = 'EUR') =>
  screen.getByRole<HTMLInputElement>('textbox', { name: `New price for ${symbol} in ${currency}` })
const rowOf = (id: string) => document.querySelector<HTMLElement>(`tr[data-commodity="${id}"]`)
async function open(book = pricesBook(), path = '/prices') {
  const m = await mountShell({ path, handlers: book.handlers })
  await settle()
  return { ...m, book }
}
const callsOf = (m: Awaited<ReturnType<typeof open>>, name: string) =>
  m.client.calls.filter((c) => c.name === name)
async function pasteDate(date: string) {
  const day = document.querySelector('[data-reka-date-field-segment="day"]') as HTMLElement
  const paste = new Event('paste', { bubbles: true, cancelable: true }) as Event & {
    clipboardData: { getData: () => string }
  }
  paste.clipboardData = { getData: () => date }
  day.dispatchEvent(paste)
  await settle()
}

describe('Update prices', () => {
  it('FEAT-PRICES-AC1: rows, last prices, stale and no price', async () => {
    await open()
    const order = [...document.querySelectorAll('tr[data-commodity]')].map(
      (r) => (r as HTMLElement).dataset.commodity,
    )
    expect(order).toEqual([ACME, VWCE, USD])
    expect(screen.queryByText(/OLDF/)).toBeNull()
    expect(screen.getByText('Securities')).toBeTruthy()
    expect(screen.getByText('Currencies')).toBeTruthy()
    const acme = within(rowOf(ACME) as HTMLElement)
    expect(acme.getByText('No price yet')).toBeTruthy()
    const vwce = within(rowOf(VWCE) as HTMLElement)
    expect(vwce.getByText('1 VWCE = 95.2 EUR')).toBeTruthy()
    expect(vwce.getByText(/Nov 1, 2026/)).toBeTruthy()
    expect(vwce.getByText(/38 days old/)).toBeTruthy()
    expect(vwce.getByRole('img', { name: 'This price is out of date' })).toBeTruthy()
    const usd = within(rowOf(USD) as HTMLElement)
    expect(usd.getByText('1 USD = 0.92 EUR')).toBeTruthy()
    expect(usd.queryByRole('img', { name: 'This price is out of date' })).toBeNull()
  })

  it('FEAT-PRICES-AC2: Enter saves, moves to the next row, Mod+Z undoes', async () => {
    const m = await open()
    await userEvent.type(field('VWCE'), '98.41{Enter}')
    await settle()
    const [set] = callsOf(m, 'set_price')
    expect(set?.request).toEqual({
      draft: { commodity: VWCE, currency: EUR, date: '2026-12-09', value: '98.41', source: 'user' },
      not_after: '2026-12-09',
    })
    expect(document.activeElement).toBe(field('USD'))
    const vwce = within(rowOf(VWCE) as HTMLElement)
    expect(vwce.getByText('1 VWCE = 98.41 EUR')).toBeTruthy()
    expect(vwce.getByText('€1,217.82')).toBeTruthy()
    expect(vwce.queryByRole('img', { name: 'This price is out of date' })).toBeNull()
    expect(field('VWCE').value).toBe('')
    ;(document.activeElement as HTMLElement).blur()
    await userEvent.keyboard('{Control>}z{/Control}')
    await settle()
    expect(callsOf(m, 'undo')).toHaveLength(1)
    const after = within(rowOf(VWCE) as HTMLElement)
    expect(after.getByText('1 VWCE = 95.2 EUR')).toBeTruthy()
    expect(after.getByRole('img', { name: 'This price is out of date' })).toBeTruthy()
    expect(after.queryByRole('img', { name: 'Saved' })).toBeNull()
  })

  it('FEAT-PRICES-AC3: a replaced price is said so, and undo brings the old one back', async () => {
    // AC2's price, entered earlier for the same date.
    const earlier = price('p0', VWCE, EUR, '2026-12-09', '98.41')
    const rows = ac1Rows()
    const vwce = rows[1]
    if (vwce)
      vwce.last = {
        rate: '98.41',
        date: '2026-12-09',
        age_days: 0,
        stale: false,
        used: [{ price: earlier, inverse: false }],
      }
    const m = await open(pricesBook({ rows, replaces: earlier }))
    await userEvent.type(field('VWCE'), '98.50{Enter}')
    await settle()
    const row = () => within(rowOf(VWCE) as HTMLElement)
    expect(row().getByText('1 VWCE = 98.50 EUR')).toBeTruthy()
    expect(row().getByText('Replaced 98.41 EUR entered earlier for this date')).toBeTruthy()
    expect(row().getByRole('img', { name: 'Saved' })).toBeTruthy()
    ;(document.activeElement as HTMLElement).blur()
    await userEvent.keyboard('{Control>}z{/Control}')
    await settle()
    expect(callsOf(m, 'undo')).toHaveLength(1)
    expect(row().getByText('1 VWCE = 98.41 EUR')).toBeTruthy()
    expect(row().queryByText(/Replaced/)).toBeNull()
    expect(row().queryByRole('img', { name: 'Saved' })).toBeNull()
  })

  it.each(['0', '-5', 'abc'])(
    'FEAT-PRICES-AC4: "%s" is kept with its error and nothing is saved',
    async (text) => {
      const m = await open()
      await userEvent.type(field('VWCE'), text)
      await userEvent.tab()
      await settle()
      expect(callsOf(m, 'set_price')).toHaveLength(0)
      expect(field('VWCE').value).toBe(text)
      expect(
        within(rowOf(VWCE) as HTMLElement).getByText('Enter a price greater than zero.'),
      ).toBeTruthy()
    },
  )

  it('FEAT-PRICES-AC4: a date later than today is refused and nothing is saved', async () => {
    const m = await open()
    await pasteDate('2026-12-10')
    expect(screen.getByText("Prices can't be dated in the future.")).toBeTruthy()
    await userEvent.type(field('VWCE'), '98.41{Enter}')
    await settle()
    expect(callsOf(m, 'set_price')).toHaveLength(0)
  })

  it('FEAT-PRICES-AC5: the date bar sets the price date and the query date', async () => {
    const m = await open()
    await pasteDate('2026-10-15')
    const pages = callsOf(m, 'price_update_page')
    expect(pages.at(-1)?.request).toMatchObject({ date: '2026-10-15' })
    await userEvent.type(field('VWCE'), '90{Enter}')
    await settle()
    expect(callsOf(m, 'set_price')[0]?.request).toMatchObject({ draft: { date: '2026-10-15' } })
  })

  it('FEAT-PRICES-AC6: the focus parameter focuses the row', async () => {
    await open(pricesBook(), `/prices?focus=${VWCE}`)
    expect(document.activeElement).toBe(field('VWCE'))
  })

  it('FEAT-PRICES-AC6: a commodity that is not held turns Show all on and is focused', async () => {
    const m = await open(pricesBook(), `/prices?focus=${OLDF}`)
    expect(screen.getByText('Not held')).toBeTruthy()
    expect(document.activeElement).toBe(field('OLDF'))
    expect(callsOf(m, 'price_update_page').at(-1)?.request).toMatchObject({ show_all: true })
    // For this visit only: the stored preference stays off.
    expect(localStorage.getItem(PREFS_KEY)).toBeNull()
  })

  it('FEAT-PRICES-AC7: the empty state offers Show all and Add a price', async () => {
    await open(pricesBook({ rows: [] }))
    expect(
      screen.getByText(
        "You don't hold any securities or foreign currencies, so there are no prices to update.",
      ),
    ).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Show all currencies and securities' })).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Add a price…' })).toBeTruthy()
  })

  it('FEAT-PRICES-AC7: without any security or foreign currency only Add a price is offered', async () => {
    await open(pricesBook({ rows: [], hasPriceable: false }))
    expect(screen.queryByRole('button', { name: 'Show all currencies and securities' })).toBeNull()
    expect(screen.getByRole('button', { name: 'Add a price…' })).toBeTruthy()
  })

  it('FEAT-PRICES-AC7: Show all lists OLDF under Not held', async () => {
    await open()
    await userEvent.click(screen.getByRole('button', { name: 'More actions' }))
    await userEvent.click(
      screen.getByRole('menuitem', { name: /Show all currencies and securities/ }),
    )
    await settle()
    expect(screen.getByText('Not held')).toBeTruthy()
    expect(rowOf(OLDF)).not.toBeNull()
  })

  it('FEAT-PRICES-AC14: every field is named for its row, and Tab goes from the name link to the field', async () => {
    await open()
    for (const [symbol] of [['ACME'], ['VWCE'], ['USD']])
      expect(field(symbol as string)).toBeTruthy()
    const link = within(rowOf(ACME) as HTMLElement).getByRole('link')
    link.focus()
    await userEvent.tab()
    expect(document.activeElement).toBe(field('ACME'))
  })

  it('FEAT-PRICES-AC16: a row priced in USD says so in its label and affix', async () => {
    const rows = ac1Rows()
    const vwce = rows[1]
    if (vwce) {
      vwce.currency = USD
      vwce.value = money('1299.38', USD)
    }
    await open(pricesBook({ rows }))
    const input = field('VWCE', 'USD')
    expect(within(input.closest('td') as HTMLElement).getByText('USD')).toBeTruthy()
  })

  it('FEAT-PRICES-AC17: a failed save keeps the text and touches no other row', async () => {
    const book = pricesBook({
      over: { set_price: failWith('price.too_many_digits') },
    })
    await open(book)
    const before = rowOf(VWCE)?.textContent
    await userEvent.type(field('VWCE'), '98.41{Enter}')
    await settle()
    expect(field('VWCE').value).toBe('98.41')
    expect(screen.getByText('This price has too many digits. Use at most 28.')).toBeTruthy()
    expect(field('ACME').value).toBe('')
    expect(rowOf(ACME)?.textContent).not.toContain('This price has too many digits')
    expect(rowOf(VWCE)?.textContent).toContain('1 VWCE = 95.2 EUR')
    const message = 'This price has too many digits. Use at most 28.'
    expect(rowOf(VWCE)?.textContent.replace(message, '')).toBe(before)
  })

  it('parses_locale_input_before_saving: de-DE "1.234,5" is sent as 1234.5', async () => {
    localStorage.setItem(PREFS_KEY, JSON.stringify({ formats: 'de-DE' }))
    const m = await open()
    await userEvent.type(field('VWCE'), '1.234,5{Enter}')
    await settle()
    expect(callsOf(m, 'set_price')[0]?.request).toMatchObject({ draft: { value: '1234.5' } })
  })

  it('a stale price dated after the chosen date shows its date without an age', async () => {
    const rows = ac1Rows()
    const vwce = rows[1]
    if (vwce?.last) vwce.last.age_days = null
    await open(pricesBook({ rows }))
    const row = within(rowOf(VWCE) as HTMLElement)
    expect(row.getByText(/Nov 1, 2026/)).toBeTruthy()
    expect(row.getByRole('img', { name: 'This price is out of date' })).toBeTruthy()
    expect(row.queryByText(/days old/)).toBeNull()
  })

  it('loading skeleton, then a failed query offers Try again', async () => {
    let fail = true
    const book = pricesBook({
      over: {
        price_update_page: (r) => {
          if (fail) throw new KuduCashError('api.internal')
          return { total: 0, held_total: 0, has_priceable: true, offset: r.offset, rows: [] }
        },
      },
    })
    await open(book)
    expect(screen.getByText(/The prices couldn't be loaded/)).toBeTruthy()
    fail = false
    await userEvent.click(screen.getByRole('button', { name: 'Try again' }))
    await settle()
    expect(screen.queryByText(/The prices couldn't be loaded/)).toBeNull()
  })
})

// --- Fetch prices (FEAT-PRICE-PROVIDERS 4) ---

const ARKK = 'c-arkk'
const ARKK_COMMODITY: CommodityDto = {
  id: ARKK,
  namespace: 'NYSE',
  symbol: 'ARKK',
  name: 'ARK Innovation',
  scale: 3,
  is_currency: false,
  isin: null,
  price_provider: 'prov-1',
  provider_params: [],
}
const withProvider = (c: CommodityDto): CommodityDto =>
  [VWCE, USD].includes(c.id) ? { ...c, price_provider: 'prov-1' } : c

/** ACME has no provider; VWCE, ARKK and USD name one. VWCE has no EUR price yet. */
function fetchBook(over: Parameters<typeof pricesBook>[0] = {}) {
  const rows = ac1Rows().map((r) => ({
    ...r,
    has_provider_reference: r.commodity !== ACME,
  }))
  const vwce = rows.find((r) => r.commodity === VWCE)
  if (vwce) {
    vwce.last = null
    vwce.value = null
  }
  rows.splice(2, 0, {
    commodity: ARKK,
    group: 'security',
    held: true,
    quantity: '3.000',
    has_provider_reference: true,
    currency: EUR,
    last: null,
    value: null,
  })
  const commodities = [...COMMODITIES, ARKK_COMMODITY].map(withProvider)
  return pricesBook({
    rows,
    ...over,
    over: {
      list_commodities: (r) => ({
        total: commodities.length,
        offset: r.offset,
        rows: commodities.slice(r.offset, r.offset + r.limit),
      }),
      ...over.over,
    },
  })
}
const fetchedEur = (p: string): PriceOutcomeDto => ({
  kind: 'fetched',
  price: p,
  currency: 'EUR',
  date: '2026-12-09',
  warnings: [],
})
const saved = (n: number, skipped: SaveFetchedDto['skipped'] = []): SaveFetchedDto => ({
  seq: n > 0 ? 42 : null,
  saved: n,
  skipped,
})
const toastText = () =>
  [...document.querySelectorAll('.k-toast__text')].map((e) => e.textContent).join('|')
const cell = (id: string) => within(rowOf(id) as HTMLElement)

/** 100 rows without a provider on page 1, and VWCE, which has one, on page 2. */
function twoPageBook(over: MockHandlers) {
  const fillers = Array.from({ length: 100 }, (_, i) => ({
    ...ARKK_COMMODITY,
    id: `f${String(i)}`,
    symbol: `F${String(i)}`,
    price_provider: null,
  }))
  const rows: PriceUpdateRowDto[] = fillers.map((c) => ({
    commodity: c.id,
    group: 'security' as const,
    held: true,
    quantity: '1.000',
    has_provider_reference: false,
    currency: EUR,
    last: null,
    value: null,
  }))
  const vwce = ac1Rows().find((r) => r.commodity === VWCE)
  if (vwce) rows.push({ ...vwce, has_provider_reference: true, last: null, value: null })
  const all = [...COMMODITIES, ...fillers]
  return pricesBook({
    rows,
    over: {
      list_commodities: (r) => ({
        total: all.length,
        offset: r.offset,
        rows: all.slice(r.offset, r.offset + r.limit),
      }),
      ...over,
    },
  })
}

describe('Fetch prices', () => {
  it('FEAT-PRICE-PROVIDERS-AC7: VWCE, ARKK, USD and a fund without a provider', async () => {
    const book = fetchBook({
      over: {
        fetch_price: (r) =>
          r.commodity_id === ARKK
            ? { kind: 'script_error', message: 'The bank answered 401', line: 7 }
            : fetchedEur(r.commodity_id === USD ? '0.92' : '98.41'),
        save_fetched_prices: (r) => saved(r.results.length),
      },
    })
    const m = await open(book)
    await userEvent.click(screen.getByRole('button', { name: 'Fetch prices' }))
    await settle()
    expect(cell(VWCE).getByText('Fetched')).toBeTruthy()
    expect(cell(USD).getByText('Fetched')).toBeTruthy()
    const failed = cell(ARKK).getByText("Couldn't fetch")
    expect(failed.getAttribute('title')).toBe('Line 7: The bank answered 401')
    const described = failed.getAttribute('aria-describedby') ?? ''
    expect(document.getElementById(described)?.textContent).toBe('Line 7: The bank answered 401')
    // The reason is there to read, not only on hover.
    expect(document.getElementById(described)?.classList.contains('k-visually-hidden')).toBe(false)
    expect((rowOf(ACME) as HTMLElement).querySelector('.fetch-cell')?.textContent ?? '').toBe('')
    const save = callsOf(m, 'save_fetched_prices')
    expect(save).toHaveLength(1)
    expect(save[0]?.request).toEqual({
      results: [
        {
          commodity_id: VWCE,
          price: '98.41',
          currency: 'EUR',
          date: '2026-12-09',
          request_date: '2026-12-09',
        },
        {
          commodity_id: USD,
          price: '0.92',
          currency: 'EUR',
          date: '2026-12-09',
          request_date: '2026-12-09',
        },
      ],
    })
    expect(
      callsOf(m, 'fetch_price').map((c) => (c.request as { currency_id: string }).currency_id),
    ).toEqual([EUR, EUR, EUR])
    expect(toastText()).toBe("Fetched 2 prices. 1 couldn't be fetched.")
    await userEvent.click(screen.getByRole('button', { name: 'Undo' }))
    await settle()
    expect(callsOf(m, 'undo')).toHaveLength(1)
  })

  it('FEAT-PRICE-PROVIDERS-AC8: the date bar off today disables Fetch prices with its explanation', async () => {
    await open(fetchBook())
    expect(screen.getByRole<HTMLButtonElement>('button', { name: 'Fetch prices' }).disabled).toBe(
      false,
    )
    await pasteDate('2026-12-01')
    const button = screen.getByRole<HTMLButtonElement>('button', { name: 'Fetch prices' })
    expect(button.disabled).toBe(true)
    const text = "Fetching gets today's prices. Set the date to today."
    expect(screen.getByText(text)).toBeTruthy()
    expect(
      document.getElementById(button.getAttribute('aria-describedby') ?? '')?.textContent,
    ).toBe(text.replace(/\s+/g, ' ').trim())
  })

  it('FEAT-PRICE-PROVIDERS-AC9: a price in another currency is saved as it is, with the no-rate hint', async () => {
    const book = fetchBook({
      over: {
        fetch_price: (r) =>
          r.commodity_id === VWCE
            ? {
                kind: 'fetched',
                price: '105.20',
                currency: 'USD',
                date: '2026-12-09',
                warnings: [],
              }
            : { kind: 'no_provider' },
        save_fetched_prices: (r) => saved(r.results.length),
      },
    })
    await open(book)
    await userEvent.click(screen.getByRole('button', { name: 'Fetch prices' }))
    await settle()
    const vwce = cell(VWCE)
    expect(vwce.getByText('Saved as 1 VWCE = 105.20 USD')).toBeTruthy()
    // The refreshed row still has no price in EUR.
    expect(
      vwce.getByText("There's no USD rate to convert it. Add a provider for USD or add a rate."),
    ).toBeTruthy()
    expect(cell(ARKK).getByText('Provider deleted. Choose another one.')).toBeTruthy()
  })

  it('FEAT-PRICE-PROVIDERS-AC11: a provider that needs approval says so, and the row menu opens it', async () => {
    const book = fetchBook({
      over: {
        fetch_price: () => ({ kind: 'needs_approval' }),
        save_fetched_prices: () => saved(0),
      },
    })
    const m = await open(book)
    await userEvent.click(screen.getByRole('button', { name: 'Fetch prices' }))
    await settle()
    expect(cell(VWCE).getByText('Needs your approval')).toBeTruthy()
    expect(callsOf(m, 'save_fetched_prices')).toHaveLength(0)
    const link = cell(VWCE).getByRole('link', { name: 'Open provider' })
    expect(link.getAttribute('href')).toBe('/settings/price-providers/prov-1')
    expect(link.getAttribute('tabindex')).toBe('-1')
    await userEvent.click(cell(VWCE).getByRole('button', { name: 'Online price actions for VWCE' }))
    expect(screen.getByRole('menuitem', { name: 'Open provider' })).toBeTruthy()
    expect(screen.getByRole('menuitem', { name: 'Edit online price…' })).toBeTruthy()
    await userEvent.keyboard('{Escape}')
    await expectNoAxeViolations(document.body)
  })

  it('FEAT-PRICE-PROVIDERS-AC6: the row menu opens the Edit online price dialog', async () => {
    const m = await open(fetchBook({ over: { list_price_providers: () => [] } }))
    await userEvent.click(cell(ACME).getByRole('button', { name: 'Online price actions for ACME' }))
    await userEvent.click(screen.getByRole('menuitem', { name: 'Edit online price…' }))
    await settle()
    expect(screen.getByRole('dialog', { name: 'Edit online price' })).toBeTruthy()
    expect(callsOf(m, 'list_price_providers').length).toBeGreaterThan(0)
  })

  it('FEAT-PRICE-PROVIDERS-AC17: a result that could not be saved says so, and the toast counts it', async () => {
    const book = fetchBook({
      over: {
        fetch_price: () => fetchedEur('98.41'),
        save_fetched_prices: () =>
          saved(2, [{ commodity_id: ARKK, reason: 'price.invalid', field: null }]),
      },
    })
    await open(book)
    await userEvent.click(screen.getByRole('button', { name: 'Fetch prices' }))
    await settle()
    expect(
      cell(ARKK).getByText("Couldn't save: ARKK was changed while fetching. Fetch again."),
    ).toBeTruthy()
    expect(toastText()).toBe("Fetched 2 prices. 1 couldn't be fetched.")
  })

  it('FEAT-PRICE-PROVIDERS-AC16: no fetched price: nothing is saved and the toast says so', async () => {
    const book = fetchBook({ over: { fetch_price: () => ({ kind: 'timed_out' }) } })
    const m = await open(book)
    await userEvent.click(screen.getByRole('button', { name: 'Fetch prices' }))
    await settle()
    expect(callsOf(m, 'save_fetched_prices')).toHaveLength(0)
    expect(toastText()).toBe('No prices could be fetched.')
    expect(screen.queryByRole('button', { name: 'Undo' })).toBeNull()
  })

  it('FEAT-PRICE-PROVIDERS-AC10: the start is announced, the button becomes Stop, and leaving cancels', async () => {
    const release: (() => void)[] = []
    const book = fetchBook({
      over: {
        fetch_price: () =>
          new Promise<PriceOutcomeDto>((resolve) => {
            release.push(() => {
              resolve(fetchedEur('1'))
            })
          }),
        cancel_price_run: () => ({}),
      },
    })
    const m = await open(book)
    await userEvent.click(screen.getByRole('button', { name: 'Fetch prices' }))
    await settle()
    expect(announcement.value).toBe('Fetching 3 prices')
    expect(screen.getByRole('button', { name: 'Stop' })).toBeTruthy()
    expect(cell(VWCE).getByText('Fetching…')).toBeTruthy()
    await m.router.push('/overview')
    await settle()
    expect(callsOf(m, 'cancel_price_run')).toHaveLength(3)
    for (const r of release) r()
    await settle()
    expect(callsOf(m, 'save_fetched_prices')).toHaveLength(0)
  })

  it('FEAT-PRICE-PROVIDERS-AC7: the palette command fetches on today with the view open', async () => {
    const book = fetchBook({
      over: {
        fetch_price: () => fetchedEur('1'),
        save_fetched_prices: (r) => saved(r.results.length),
      },
    })
    const m = await open(book, '/overview')
    await m.router.push({ path: '/prices', query: { fetch: '1' } })
    await settle()
    expect(callsOf(m, 'fetch_price')).toHaveLength(3)
    expect(m.router.currentRoute.value.query.fetch).toBeUndefined()
  })

  it('FEAT-PRICE-PROVIDERS-AC7: every listed row is fetched, also those of pages not loaded yet', async () => {
    const m = await open(
      twoPageBook({
        fetch_price: () => fetchedEur('98.41'),
        save_fetched_prices: (r) => saved(r.results.length),
      }),
    )
    // The provider row is on page 2, yet the action is there.
    expect(rowOf(VWCE)).toBeNull()
    await userEvent.click(screen.getByRole('button', { name: 'Fetch prices' }))
    await settle()
    expect(
      callsOf(m, 'price_update_page').map((c) => (c.request as { offset: number }).offset),
    ).toContain(100)
    expect(callsOf(m, 'fetch_price')).toHaveLength(1)
    expect(announcement.value).toContain('1 price')
    expect(cell(VWCE).getByText('Fetched')).toBeTruthy()
  })

  it('FEAT-PRICE-PROVIDERS-AC10: Stop while the remaining pages load fetches nothing', async () => {
    const book = twoPageBook({ fetch_price: () => fetchedEur('98.41') })
    const page = book.handlers.price_update_page
    let loadPage2 = (): void => undefined
    book.handlers.price_update_page = (r) =>
      r.offset === 0 || !page
        ? (page?.(r) ?? Promise.reject(new Error('no pages')))
        : new Promise((resolve) => {
            loadPage2 = () => {
              resolve(page(r))
            }
          })
    const m = await open(book)
    await userEvent.click(screen.getByRole('button', { name: 'Fetch prices' }))
    await settle()
    await userEvent.click(screen.getByRole('button', { name: 'Stop' }))
    await settle()
    loadPage2()
    await settle()
    expect(callsOf(m, 'fetch_price')).toHaveLength(0)
    expect(screen.queryByRole('button', { name: 'Stop' })).toBeNull()
    expect(screen.getByRole('button', { name: 'Fetch prices' })).toBeTruthy()
  })

  it('FEAT-PRICE-PROVIDERS-AC10: Stop keeps the focus while the run stops, then Fetch prices has it', async () => {
    const release: (() => void)[] = []
    const book = fetchBook({
      over: {
        fetch_price: () =>
          new Promise<PriceOutcomeDto>((_resolve, reject) => {
            release.push(() => {
              reject(new KuduCashError('price_run.cancelled'))
            })
          }),
        cancel_price_run: () => ({}),
      },
    })
    await open(book)
    await userEvent.click(screen.getByRole('button', { name: 'Fetch prices' }))
    await settle()
    const stop = screen.getByRole('button', { name: 'Stop' })
    await userEvent.click(stop)
    await settle()
    expect(document.activeElement).toBe(stop)
    expect(stop.getAttribute('aria-disabled')).toBe('true')
    for (const r of release) r()
    await settle()
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Fetch prices' }))
  })
})

describe('Update prices: securities', () => {
  async function mount(book = pricesBook()) {
    return await mountComponent(UpdatePricesView, { path: '/prices', handlers: book.handlers })
  }
  async function chooseFromMenu(name: string) {
    await userEvent.click(screen.getByRole('button', { name: 'More actions' }))
    await userEvent.click(screen.getByRole('menuitem', { name }))
    await settle()
  }

  it('FEAT-COMMODITIES-AC3: the menu adds a security and leads to Securities', async () => {
    const m = await mount()
    await chooseFromMenu('Add security…')
    expect(useSecurityDialogs().open).toEqual({ kind: 'add' })
    await chooseFromMenu('Manage securities')
    expect(m.router.currentRoute.value.path).toBe('/securities')
  })

  it('FEAT-COMMODITIES-AC3: the empty state offers Add security…', async () => {
    await mount(pricesBook({ rows: [], hasPriceable: false }))
    await userEvent.click(screen.getByRole('button', { name: 'Add security…' }))
    expect(useSecurityDialogs().open).toEqual({ kind: 'add' })
  })

  it('FEAT-COMMODITIES 4.5: a read-only book disables Add security…', async () => {
    await mount(pricesBook({ rows: [] }))
    useConnectionStore().rewriting = true
    await settle()
    expect(screen.getByRole<HTMLButtonElement>('button', { name: 'Add security…' }).disabled).toBe(
      true,
    )
    await userEvent.click(screen.getByRole('button', { name: 'More actions' }))
    expect(
      screen.getByRole('menuitem', { name: 'Add security…' }).getAttribute('aria-disabled'),
    ).toBe('true')
  })
})

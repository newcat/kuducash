import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { KuduCashError } from '@/api/errors'
import { PREFS_KEY } from '@/stores/prefs'
import { EUR, failWith, mountShell, settle, stubLayout } from '@/test/shell'
import { OLDF, USD, VWCE, ACME, ac1Rows, pricesBook, price, money } from './testing'

// A frozen Date would make Vue skip bubbling listeners; the view's "today" is replaced instead.
vi.mock('@/api/queries', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/api/queries')>()),
  localToday: () => '2026-12-09',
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

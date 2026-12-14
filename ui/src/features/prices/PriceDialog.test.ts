import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { PREFS_KEY } from '@/stores/prefs'
import { expectNoForbiddenTerm } from '@/test/terms'
import { EUR, failWith, mountShell, settle, stubLayout } from '@/test/shell'
import { usePriceDialog } from './dialog'
import { ACME, USD, VWCE, listRow, price, pricesBook } from './testing'

// A frozen Date would make Vue skip bubbling listeners; the dialog's "today" is replaced instead.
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

const dialog = () => screen.getByRole('dialog')
const priceField = () => within(dialog()).getByLabelText<HTMLInputElement>('Price')
async function open(over = {}, path = '/overview') {
  const book = pricesBook({
    over: {
      price_update_row: (r) => ({
        commodity: r.commodity,
        group: 'security',
        held: true,
        quantity: '1',
        currency: EUR,
        last: null,
        value: null,
      }),
      user_price_on: () => null,
      ...over,
    },
  })
  const m = await mountShell({ path, handlers: book.handlers })
  await settle()
  return { ...m, book }
}
const calls = (m: Awaited<ReturnType<typeof open>>, name: string) =>
  m.client.calls.filter((c) => c.name === name)
async function choose(label: string, option: string) {
  await userEvent.click(within(dialog()).getByRole('combobox', { name: label }))
  await settle()
  await userEvent.click(screen.getByRole('option', { name: option }))
  await settle()
}
async function pasteDate(text: string) {
  const paste = new Event('paste', { bubbles: true, cancelable: true }) as Event & {
    clipboardData: { getData: () => string }
  }
  paste.clipboardData = { getData: () => text }
  dialog().querySelector('[data-reka-date-field-segment="day"]')?.dispatchEvent(paste)
  await settle()
}
const save = async () => {
  await userEvent.click(within(dialog()).getByRole('button', { name: 'Save' }))
  await settle()
}

describe('Add a price dialog', () => {
  it('FEAT-PRICES-AC12: warns when a User price exists for the date, and saving replaces it', async () => {
    const m = await open({
      user_price_on: () => price('p0', VWCE, EUR, '2026-12-09', '98.10'),
    })
    usePriceDialog().openAdd({ commodity: VWCE })
    await settle()
    await userEvent.type(priceField(), '98.50')
    await settle()
    expect(
      within(dialog()).getByText(
        "There's already a price for this date (98.10 EUR). Saving replaces it.",
      ),
    ).toBeTruthy()
    await save()
    expect(calls(m, 'set_price')[0]?.request).toEqual({
      draft: { commodity: VWCE, currency: EUR, date: '2026-12-09', value: '98.50', source: 'user' },
      not_after: '2026-12-09',
    })
    expect(screen.queryByRole('dialog')).toBeNull()
  })

  it('FEAT-OVERVIEW-AC4: saving a price invalidates the Overview queries', async () => {
    const m = await open()
    const invalidate = vi.spyOn(m.queryClient, 'invalidateQueries')
    usePriceDialog().openAdd({ commodity: VWCE })
    await settle()
    await userEvent.type(priceField(), '98.50')
    await settle()
    await save()
    expect(calls(m, 'set_price')).toHaveLength(1)
    expect(invalidate).toHaveBeenCalledWith({ queryKey: ['overview'] })
  })

  it('FEAT-PRICES-AC12: a price in its own currency is refused before the core is asked', async () => {
    const m = await open()
    usePriceDialog().openAdd({ commodity: USD })
    await settle()
    await choose('Price in', 'USD · US dollar')
    await userEvent.type(priceField(), '1.1')
    await save()
    expect(
      within(dialog()).getByText(/A price compares two different currencies or securities/),
    ).toBeTruthy()
    expect(calls(m, 'set_price')).toHaveLength(0)
  })

  it('FEAT-PRICES-AC12: zero, a future date and a core refusal are inline messages', async () => {
    const m = await open({ set_price: failWith('price.too_many_digits') })
    usePriceDialog().openAdd({ commodity: VWCE })
    await settle()
    await userEvent.type(priceField(), '0')
    await save()
    expect(within(dialog()).getByText('Enter a price greater than zero.')).toBeTruthy()
    await pasteDate('2026-12-10')
    await save()
    expect(within(dialog()).getByText("Prices can't be dated in the future.")).toBeTruthy()
    expect(calls(m, 'set_price')).toHaveLength(0)
    await pasteDate('2026-12-09')
    await userEvent.clear(priceField())
    await userEvent.type(priceField(), '98.41')
    await save()
    expect(
      within(dialog()).getByText('This price has too many digits. Use at most 28.'),
    ).toBeTruthy()
    expect(priceField().value).toBe('98.41')
  })

  it('FEAT-PRICES-AC10: editing an Import price shows the note and calls edit_price', async () => {
    const imported = listRow(price('p-imp', VWCE, EUR, '2026-12-01', '101.00', 'import'))
    const m = await open()
    usePriceDialog().openEdit(imported)
    await settle()
    expect(
      within(dialog()).getByText('After you change it, this price counts as entered by you.'),
    ).toBeTruthy()
    expect(within(dialog()).getByRole('heading', { name: 'Edit price' })).toBeTruthy()
    await userEvent.clear(priceField())
    await userEvent.type(priceField(), '100.00')
    await settle()
    expect(calls(m, 'user_price_on').at(-1)?.request).toMatchObject({ except: 'p-imp' })
    await save()
    expect(calls(m, 'edit_price')[0]?.request).toEqual({
      id: 'p-imp',
      currency: EUR,
      date: '2026-12-01',
      value: '100.00',
      not_after: '2026-12-09',
    })
  })

  it('the commodity is fixed when opened from a list or an edit, and required from the palette', async () => {
    const m = await open()
    usePriceDialog().openAdd({ commodity: VWCE })
    await settle()
    expect(
      within(dialog())
        .getByRole('combobox', { name: 'Security or currency' })
        .hasAttribute('disabled') ||
        within(dialog())
          .getByRole('combobox', { name: 'Security or currency' })
          .getAttribute('aria-disabled') === 'true',
    ).toBe(true)
    usePriceDialog().close()
    await settle()
    usePriceDialog().openAdd()
    await settle()
    await userEvent.type(priceField(), '5')
    await save()
    expect(within(dialog()).getByText('Choose a security or currency.')).toBeTruthy()
    expect(calls(m, 'set_price')).toHaveLength(0)
    await choose('Security or currency', 'ACME · Acme Corp')
    await save()
    expect(calls(m, 'set_price')[0]?.request).toMatchObject({ draft: { commodity: ACME } })
  })

  it('FEAT-PRICES-AC15: plain says Security or currency, expert says Commodity', async () => {
    await open()
    usePriceDialog().openAdd()
    await settle()
    expectNoForbiddenTerm(dialog().textContent)
    expect(within(dialog()).getByRole('combobox', { name: 'Security or currency' })).toBeTruthy()
    cleanup()
    localStorage.setItem(PREFS_KEY, JSON.stringify({ expert: true }))
    await open()
    usePriceDialog().openAdd()
    await settle()
    expect(within(dialog()).getByRole('combobox', { name: 'Commodity' })).toBeTruthy()
  })
})

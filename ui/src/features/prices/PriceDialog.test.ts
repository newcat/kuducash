import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { useConnectionStore } from '@/stores/connection'
import { PREFS_KEY } from '@/stores/prefs'
import { expectNoForbiddenTerm } from '@/test/terms'
import { EUR, failWith } from '@/test/book'
import { settle, stubLayout } from '@/test/dom'
import { mountComponent } from '@/test/mount'
import { usePriceDialog } from './dialog'
import PriceDialogHost from './PriceDialogHost.vue'
import { ACME, COMMODITIES, VWCE, listRow, price, pricesBook } from './testing'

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
        has_provider_reference: false,
        currency: EUR,
        last: null,
        value: null,
      }),
      user_price_on: () => null,
      ...over,
    },
  })
  const m = await mountComponent(PriceDialogHost, { path, handlers: book.handlers })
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

  // Which prices the dialog refuses before asking the core is priceErrors's rule
  // (present.test.ts, with a price in its own currency); this checks the dialog shows them.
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

  it('waits for the commodities before showing the form, also when editing a price', async () => {
    let loaded: () => void = () => undefined
    const gate = new Promise<void>((resolve) => (loaded = resolve))
    const book = pricesBook({ over: { user_price_on: () => null } })
    const list = book.handlers.list_commodities
    if (!list) throw new Error('the book lists its commodities')
    await mountComponent(PriceDialogHost, {
      handlers: { ...book.handlers, list_commodities: async (r) => (await gate, list(r)) },
    })
    usePriceDialog().openEdit(listRow(price('p-1', VWCE, EUR, '2026-12-01', '101.00')))
    await settle()
    expect(within(dialog()).queryByLabelText('Price')).toBeNull()
    loaded()
    await settle()
    expect(priceField().value).toBe('101.00')
  })

  const addSecurity = () => within(dialog()).queryByRole('button', { name: 'Add security…' })

  it('FEAT-COMMODITIES-AC11: a security added from the dialog is selected; date and price stay', async () => {
    const added = { ...COMMODITIES[2]!, id: 'c-new', symbol: 'NEW', name: 'New Fund' }
    let commodities = COMMODITIES
    const m = await open({
      list_commodities: () => ({ total: commodities.length, offset: 0, rows: commodities }),
      create_security: () => {
        commodities = [...commodities, added]
        return { value: { security: added, account: null }, seq: 1 }
      },
    })
    usePriceDialog().openAdd()
    await settle()
    await pasteDate('2026-12-01')
    await userEvent.type(priceField(), '98.50')
    // Cancelled first: nothing is lost, and the focus is back on the button.
    await userEvent.click(addSecurity() as HTMLElement)
    await settle()
    const security = () => screen.getByRole('dialog', { name: 'Add security' })
    await userEvent.click(within(security()).getByRole('button', { name: 'Cancel' }))
    await settle()
    expect(priceField().value).toBe('98.50')
    expect(document.activeElement).toBe(addSecurity())

    await userEvent.click(addSecurity() as HTMLElement)
    await settle()
    // The account is offered here.
    expect(
      within(security()).getByLabelText('Create an account to track what you own'),
    ).toBeTruthy()
    await userEvent.type(within(security()).getByLabelText('Name'), 'New Fund')
    await userEvent.type(within(security()).getByLabelText('Symbol'), 'NEW')
    await userEvent.click(within(security()).getByRole('button', { name: 'Add security' }))
    await settle()
    expect(screen.queryByRole('dialog', { name: 'Add security' })).toBeNull()
    expect(
      within(dialog()).getByRole<HTMLInputElement>('combobox', { name: 'Security or currency' })
        .value,
    ).toContain('NEW')
    await save()
    expect(calls(m, 'set_price')[0]?.request).toMatchObject({
      draft: { commodity: 'c-new', date: '2026-12-01', value: '98.50' },
    })
  })

  it('FEAT-COMMODITIES 4.5: a read-only book disables Add security…', async () => {
    await open()
    usePriceDialog().openAdd()
    await settle()
    useConnectionStore().rewriting = true
    await settle()
    expect((addSecurity() as HTMLButtonElement).disabled).toBe(true)
  })

  it('FEAT-COMMODITIES-AC11: no Add security… when the security is fixed', async () => {
    await open()
    usePriceDialog().openAdd({ commodity: VWCE })
    await settle()
    expect(addSecurity()).toBeNull()
  })
})

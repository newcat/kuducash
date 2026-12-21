// @vitest-environment node
import { describe, expect, it } from 'vitest'
import type { CommodityDto, PriceListRowDto } from '@/api/generated/types'
import type { FormatContext } from '@/i18n/context'
import { commodityTitle, priceErrors, priceText, rowActions, sourceLabel } from './present'

const ctx = (formats: string): FormatContext => ({
  language: formats.startsWith('de') ? 'de' : 'en',
  formats,
  dateFormat: 'region',
  firstDay: 'region',
  defaultCurrency: 'EUR',
})
const en = ctx('en-US')

const VWCE: CommodityDto = {
  id: 'vwce',
  namespace: 'XETRA',
  symbol: 'VWCE',
  name: 'Vanguard FTSE All-World',
  scale: 3,
  is_currency: false,
  isin: null,
  price_provider: null,
  provider_params: [],
}
const EUR: CommodityDto = {
  id: 'eur',
  namespace: 'CURRENCY',
  symbol: 'EUR',
  name: 'Euro',
  scale: 2,
  is_currency: true,
  isin: null,
  price_provider: null,
  provider_params: [],
}
const USD: CommodityDto = { ...EUR, id: 'usd', symbol: 'USD', name: 'US dollar' }

describe('commodityTitle', () => {
  it('FEAT-PRICES-AC15: plain shows symbol and name, expert adds the namespace of a security', () => {
    expect(commodityTitle(VWCE, false)).toBe('VWCE · Vanguard FTSE All-World')
    expect(commodityTitle(VWCE, true)).toBe('XETRA:VWCE · Vanguard FTSE All-World')
    expect(commodityTitle(USD, true)).toBe('USD · US dollar')
  })
})

describe('priceText', () => {
  it('writes a price as recorded, inverse ones included', () => {
    expect(priceText({ commodity: VWCE, currency: EUR, value: '95.2' }, en)).toBe(
      '1 VWCE = 95.2 EUR',
    )
    expect(priceText({ commodity: EUR, currency: USD, value: '1.087' }, en)).toBe(
      '1 EUR = 1.087 USD',
    )
  })
})

describe('sourceLabel and rowActions', () => {
  it('maps sources to catalog keys', () => {
    expect(sourceLabel('user')).toBe('prices.source.user')
    expect(sourceLabel('transaction')).toBe('prices.source.transaction')
    expect(sourceLabel('import')).toBe('prices.source.import')
    expect(sourceLabel('online')).toBe('prices.source.online')
  })
  const row = (source: PriceListRowDto['price']['source']): PriceListRowDto => ({
    price: {
      id: 'p',
      commodity: 'vwce',
      currency: 'eur',
      date: '2026-11-01',
      value: '1',
      source,
      transaction: source === 'transaction' ? 't1' : null,
      entered_at: '2026-11-01T08:00:00Z',
    },
    inverse: false,
    used: false,
    go_to_account: null,
  })
  it('FEAT-PRICES-AC9: transaction prices go to the transaction and show history only', () => {
    expect(rowActions(row('user'))).toEqual(['edit', 'delete', 'history'])
    expect(rowActions(row('import'))).toEqual(['edit', 'delete', 'history'])
    expect(rowActions(row('online'))).toEqual(['delete', 'history'])
    expect(rowActions(row('transaction'))).toEqual(['goToTransaction', 'history'])
  })
})

describe('the price dialog checks before asking the core (FEAT-PRICES 5)', () => {
  const TODAY = '2026-12-09'
  const valid = { commodity: 'c-vwce', currency: 'c-eur', date: TODAY, price: '98.50' }

  it('a complete price has no errors', () => {
    expect(priceErrors(valid, TODAY)).toEqual({})
  })

  it('FEAT-PRICES-AC12: a price in its own currency is refused', () => {
    expect(priceErrors({ ...valid, currency: 'c-vwce' }, TODAY)).toEqual({
      currency: 'error.price.same_commodity',
    })
  })

  it('FEAT-PRICES-AC12: no price (empty or zero) and a future date are refused', () => {
    expect(priceErrors({ ...valid, price: null }, TODAY)).toEqual({ price: 'prices.invalid' })
    expect(priceErrors({ ...valid, date: '2026-12-10' }, TODAY)).toEqual({ date: 'prices.future' })
  })

  it('from the palette, the commodity and the date are required', () => {
    expect(priceErrors({ ...valid, commodity: null, date: null }, TODAY)).toEqual({
      commodity: 'prices.dialog.commodity_required',
      date: 'prices.dialog.date_required',
    })
  })
})

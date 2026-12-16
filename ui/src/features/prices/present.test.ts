// @vitest-environment node
import { describe, expect, it } from 'vitest'
import type { CommodityDto, PriceListRowDto } from '@/api/generated/types'
import type { FormatContext } from '@/i18n/context'
import { commodityTitle, priceText, rowActions, sourceLabel } from './present'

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
}
const EUR: CommodityDto = {
  id: 'eur',
  namespace: 'CURRENCY',
  symbol: 'EUR',
  name: 'Euro',
  scale: 2,
  is_currency: true,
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

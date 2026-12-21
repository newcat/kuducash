// @vitest-environment node
import { afterEach, describe, expect, it } from 'vitest'
import { createKuduCashI18n } from '@/i18n'
import type { FormatContext } from '../context'
import type { UiLanguage } from '../locale'
import type { CommodityView } from './commodity'
import { commodityView } from './commodity'
import { formatDate, formatTimestamp } from './date'
import { formatMoney } from './money'
import { formatDecimal } from './number'
import { amountSpeech } from './speech'

const NBSP = ' '
const eur = { kind: 'currency', code: 'EUR', scale: 2 } as const
const usd = { ...eur, code: 'USD' } as const
const jpy = { kind: 'currency', code: 'JPY', scale: 0 } as const
const btc: CommodityView = { kind: 'security', symbol: 'BTC', namespace: 'CRYPTO', scale: 8 }
const vwce: CommodityView = { kind: 'security', symbol: 'VWCE', namespace: 'FUND', scale: 3 }
const ctx = (formats: string, language: UiLanguage = 'en'): FormatContext => ({
  language,
  formats,
  dateFormat: 'region',
  firstDay: 'region',
  defaultCurrency: 'EUR',
})
/** CLDR spacing is authoritative (NFR-I18N 3.1): compare with ordinary spaces. */
const plain = (s: string) => s.replace(/[  ]/g, ' ')

const tz = process.env.TZ
afterEach(() => {
  process.env.TZ = tz
})

describe('money', () => {
  it('NFR-I18N-AC1: en-US', () => {
    expect(formatMoney('1234567.89', eur, ctx('en-US'))).toBe('€1,234,567.89')
    expect(formatMoney('-42.50', eur, ctx('en-US'))).toBe('−€42.50')
    expect(plain(formatMoney('1250.00', usd, ctx('en-US')))).toBe('USD 1,250.00')
    expect(plain(formatMoney('1000', jpy, ctx('en-US')))).toBe('JPY 1,000')
  })

  it('NFR-I18N-AC1: de-DE', () => {
    expect(plain(formatMoney('1234567.89', eur, ctx('de-DE')))).toBe('1.234.567,89 €')
    expect(plain(formatMoney('-42.50', eur, ctx('de-DE')))).toBe('−42,50 €')
    expect(plain(formatMoney('1250.00', usd, ctx('de-DE')))).toBe('1.250,00 USD')
    expect(plain(formatMoney('1000', jpy, ctx('de-DE')))).toBe('1.000 JPY')
  })

  it('NFR-I18N-AC2: 28 significant digits stay exact', () => {
    expect(formatDecimal('1234567890123456789012345.678', 'en-US', 3)).toBe(
      '1,234,567,890,123,456,789,012,345.678',
    )
    expect(formatDecimal('-0.10', 'en-US', 2)).toBe('−0.10')
  })

  it('formats at the commodity scale without trimming', () => {
    expect(formatMoney('0.00100000', btc, ctx('en-US'))).toBe(`0.00100000${NBSP}BTC`)
    expect(formatMoney('0.00100000', btc, ctx('de-DE'))).toBe(`0,00100000${NBSP}BTC`)
    expect(formatMoney('12.375', vwce, ctx('en-US'), { expert: true })).toBe(
      `12.375${NBSP}FUND:VWCE`,
    )
    expect(formatMoney('1234567.89', eur, ctx('hi-IN'))).toBe('€12,34,567.89')
    expect(formatMoney('12.5', eur, ctx('en-US'))).toBe('€12.50')
  })

  it('sign styles: always, auto, never', () => {
    expect(formatMoney('1250.00', eur, ctx('en-US'), { sign: 'always' })).toBe('+€1,250.00')
    expect(formatMoney('-1250.00', eur, ctx('en-US'), { sign: 'always' })).toBe('−€1,250.00')
    expect(formatMoney('0.00', eur, ctx('en-US'), { sign: 'always' })).toBe('€0.00')
    expect(formatMoney('-42.50', eur, ctx('en-US'), { sign: 'never' })).toBe('€42.50')
    expect(formatMoney('-12.375', vwce, ctx('en-US'))).toBe(`−12.375${NBSP}VWCE`)
  })

  it('commodityView maps a CommodityDto', () => {
    expect(
      commodityView({
        id: 'x',
        namespace: 'CURRENCY',
        symbol: 'EUR',
        name: 'Euro',
        scale: 2,
        is_currency: true,
        isin: null,
        price_provider: null,
        provider_params: [],
      }),
    ).toEqual(eur)
  })
})

describe('dates', () => {
  it('NFR-I18N-AC7: post date in three time zones', () => {
    for (const zone of ['Pacific/Honolulu', 'UTC', 'Pacific/Kiritimati']) {
      process.env.TZ = zone
      expect(formatDate('2026-11-28', ctx('en-US'), 'short')).toBe('11/28/2026')
      expect(formatDate('2026-11-28', ctx('de-DE'), 'short')).toBe('28.11.2026')
      expect(formatDate('2026-11-28', { ...ctx('de-DE'), dateFormat: 'iso' }, 'short')).toBe(
        '2026-11-28',
      )
    }
  })

  it('date styles of NFR-I18N 5.2', () => {
    expect(formatDate('2026-11-28', ctx('en-US'), 'medium')).toBe('Nov 28, 2026')
    expect(formatDate('2026-11-28', ctx('de-DE', 'de'), 'medium')).toBe('28. Nov. 2026')
    expect(formatDate('2026-11-28', ctx('en-US'), 'long')).toBe('Saturday, November 28, 2026')
    expect(formatDate('2026-11-28', ctx('de-DE', 'de'), 'long')).toBe('Samstag, 28. November 2026')
    expect(formatDate('2026-11-28', { ...ctx('de-DE'), dateFormat: 'iso' }, 'long')).toBe(
      '2026-11-28 (Saturday)',
    )
  })

  it('NFR-I18N-AC8: timestamp in Europe/Berlin', () => {
    process.env.TZ = 'Europe/Berlin'
    expect(formatTimestamp('2026-11-28T13:05:00Z', ctx('de-DE', 'de'))).toBe('28. Nov. 2026, 14:05')
    expect(plain(formatTimestamp('2026-11-28T13:05:00Z', ctx('en-US')))).toBe(
      'Nov 28, 2026, 2:05 PM',
    )
  })
})

describe('speech', () => {
  const en = createKuduCashI18n('en')
  const de = createKuduCashI18n('de')
  const tEn = (k: string, p?: Record<string, string>) => en.global.t(k, p ?? {})
  const tDe = (k: string, p?: Record<string, string>) => de.global.t(k, p ?? {})

  it('NFR-I18N-AC10: English', () => {
    expect(amountSpeech('-42.50', eur, ctx('en-US'), tEn)).toBe('minus 42 euros 50')
    expect(amountSpeech('1250.00', eur, ctx('en-US'), tEn, { sign: 'always' })).toBe(
      'plus 1,250 euros',
    )
    expect(amountSpeech('1.00', usd, ctx('en-US'), tEn)).toBe('1 US dollar')
    expect(amountSpeech('1000', jpy, ctx('en-US'), tEn)).toBe('1,000 Japanese yen')
    expect(amountSpeech('-12.375', vwce, ctx('en-US'), tEn)).toBe('minus 12.375 shares of VWCE')
  })

  it('NFR-I18N-AC10: German', () => {
    expect(amountSpeech('-42.50', eur, ctx('de-DE', 'de'), tDe)).toBe('minus 42 Euro 50')
    expect(amountSpeech('1250.00', eur, ctx('de-DE', 'de'), tDe, { sign: 'always' })).toBe(
      'plus 1.250 Euro',
    )
    expect(amountSpeech('-12.375', vwce, ctx('de-DE', 'de'), tDe)).toBe('minus 12,375 Anteile VWCE')
  })
})

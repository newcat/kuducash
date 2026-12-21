// @vitest-environment node
import { describe, expect, it } from 'vitest'
import type { AccountDto, CommodityDto, ReconcileSummaryDto } from '@/api/generated/types'
import { createKuduCashI18n } from '@/i18n'
import type { FormatContext, Translate } from '@/i18n/context'
import { ACCOUNTS, EUR } from '@/test/shell'
import { balanceLabel, canReconcile, expertHint, tickedText } from './present'

const i18n = createKuduCashI18n('en')
const t: Translate = (key, params) => i18n.global.t(key, params ?? {})
const ctx: FormatContext = {
  language: 'en',
  formats: 'en-US',
  dateFormat: 'region',
  firstDay: 'region',
  defaultCurrency: 'EUR',
}
const eur: CommodityDto = {
  id: EUR,
  namespace: 'CURRENCY',
  symbol: 'EUR',
  name: 'Euro',
  scale: 2,
  is_currency: true,
  isin: null,
  price_provider: null,
  provider_params: [],
}
const shares: CommodityDto = {
  id: 'c-acme',
  namespace: 'NASDAQ',
  symbol: 'ACME',
  name: 'Acme',
  scale: 4,
  is_currency: false,
  isin: null,
  price_provider: null,
  provider_params: [],
}
const byId = (id: string) => ACCOUNTS.find((a) => a.id === id) as AccountDto

function summary(over: Partial<ReconcileSummaryDto> = {}): ReconcileSummaryDto {
  return {
    statement: { date: '2026-11-30', ending_balance: '1407.50' },
    commodity: EUR,
    starting: '0',
    ticked_in: '2400.00',
    ticked_out: '-42.50',
    ending: '1407.50',
    difference: '-950.00',
    balanced: false,
    ...over,
  }
}

describe('reconcile presentation', () => {
  it('FEAT-RECONCILE-AC13: canReconcile is false for categories, groups, Equity and security accounts', () => {
    expect(canReconcile(byId('checking'), eur)).toBe(true)
    expect(canReconcile(byId('card'), eur)).toBe(true)
    for (const id of ['salary', 'groceries', 'food', 'adjust', 'opening']) {
      expect(canReconcile(byId(id), eur), id).toBe(false)
    }
    expect(canReconcile({ ...byId('checking'), placeholder: true }, eur)).toBe(false)
    expect(canReconcile({ ...byId('checking'), kind: 'investment' }, shares)).toBe(false)
    expect(canReconcile(byId('checking'), undefined)).toBe(false)
  })

  it("the balance label follows the class, and expert mode reads 'Ending balance (debit positive)'", () => {
    expect(t(balanceLabel(byId('checking'), false))).toBe('Balance on statement')
    expect(t(balanceLabel(byId('card'), false))).toBe('Amount owed on statement')
    expect(t(balanceLabel(byId('card'), true))).toBe('Ending balance (debit positive)')
  })

  it("FEAT-RECONCILE-AC3: the ticked text reads '+€2,400.00 in · −€42.50 out'", () => {
    expect(tickedText(summary(), { kind: 'currency', code: 'EUR', scale: 2 }, ctx, t)).toBe(
      '+€2,400.00 in · −€42.50 out',
    )
  })

  it("the expert hint for a credit card reads 'Amount owed: €312.40' for '-312.40'", () => {
    const view = { kind: 'currency', code: 'EUR', scale: 2 } as const
    expect(expertHint('-312.40', byId('card'), view, ctx, t)).toBe('Amount owed: €312.40')
    expect(expertHint('50', byId('checking'), view, ctx, t)).toBe('Balance: €50.00')
    expect(expertHint(null, byId('card'), view, ctx, t)).toBeNull()
  })
})

import { cleanup, render, screen } from '@testing-library/vue'
import { afterEach, describe, expect, it } from 'vitest'
import { clientKey } from '@/api'
import { createMockClient } from '@/api/mock'
import type { CommodityDto } from '@/api/generated/types'
import { testGlobal } from '@/test/global'
import ConvertedField from './ConvertedField.vue'

afterEach(() => {
  cleanup()
})

const currency = (id: string, symbol: string): CommodityDto => ({
  id,
  namespace: 'CURRENCY',
  symbol,
  name: symbol,
  scale: 2,
  is_currency: true,
  isin: null,
  price_provider: null,
  provider_params: [],
})

describe('ConvertedField', () => {
  it('FEAT-REGISTER-AC10: the first keystroke reaches the converted amount before it is marked typed into', () => {
    // As in EntryAmountField: a browser runs microtasks between a keystroke's listeners, so
    // marking the field touched before it read the key would put the old text back.
    const order: string[] = []
    const global = testGlobal()
    render(ConvertedField, {
      props: {
        commodity: currency('c-usd', 'USD'),
        other: currency('c-eur', 'EUR'),
        date: '2026-12-08',
        source: '920.00',
        modelValue: '1000.00',
        touched: false,
        'onUpdate:modelValue': () => order.push('value'),
        'onUpdate:touched': () => order.push('touched'),
      },
      global: {
        ...global,
        provide: {
          ...global.provide,
          [clientKey as symbol]: createMockClient({
            suggest_conversion: () => null,
          }),
        },
      },
    })
    const input = screen.getByLabelText<HTMLInputElement>('Amount in USD')
    input.value = '990.00'
    input.dispatchEvent(new InputEvent('input', { bubbles: true, inputType: 'insertText' }))
    expect(order).toEqual(['value', 'touched'])
  })
})

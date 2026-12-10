import { mount, type VueWrapper } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import type { CommodityView } from '@/i18n/format/commodity'
import { testGlobal } from '@/test/global'
import OAmount from './OAmount.vue'
import OAmountInput from './OAmountInput.vue'

const eur: CommodityView = { kind: 'currency', code: 'EUR', scale: 2 }
const usd: CommodityView = { kind: 'currency', code: 'USD', scale: 2 }

const amount = (value: string, role: 'flow' | 'balance' | 'headline' | 'expert' = 'flow') =>
  mount(OAmount, { props: { value, commodity: eur, role }, global: testGlobal() })
const visible = (w: VueWrapper) => w.get('[aria-hidden="true"]').text()
const spoken = (w: VueWrapper) => w.get('.o-visually-hidden').text()

describe('OAmount', () => {
  it('UX-DESIGN-SYSTEM-AC7: money in, money out and zero', () => {
    const a = amount('1250.00')
    expect(visible(a)).toBe('+€1,250.00')
    expect(a.classes()).toContain('o-amount--positive')
    expect(spoken(a)).toBe('plus 1,250 euros')
    const b = amount('-42.50')
    expect(visible(b)).toBe('−€42.50')
    expect(b.classes()).not.toContain('o-amount--positive')
    expect(spoken(b)).toBe('minus 42 euros 50')
    const z = amount('0.00')
    expect(visible(z)).toBe('€0.00')
    expect(z.classes()).not.toContain('o-amount--positive')
  })

  it('balances, headlines and expert columns', () => {
    expect(visible(amount('3180.25', 'balance'))).toBe('€3,180.25')
    expect(visible(amount('-120.00', 'balance'))).toBe('−€120.00')
    const headline = amount('48210.00', 'headline')
    expect(visible(headline)).toBe('€48,210.00')
    expect(headline.classes()).not.toContain('o-amount--positive')
    expect(visible(amount('-42.50', 'expert'))).toBe('€42.50')
  })

  it('has the data-amount marker and the tabular class', () => {
    const a = amount('1.00', 'balance')
    expect(a.attributes('data-amount')).toBeDefined()
    expect(a.classes()).toContain('o-amount')
  })
})

describe('OAmountInput', () => {
  const input = (format = {}, commodity = eur) =>
    mount(OAmountInput, {
      props: { modelValue: null, commodity, label: 'Amount' },
      global: testGlobal({ format }),
    })

  it('OAmountInput with signDisplay exceptZero shows the sign of its model once left', async () => {
    const w = mount(OAmountInput, {
      props: { modelValue: '-42.50', commodity: eur, label: 'Amount', signDisplay: 'exceptZero' },
      global: testGlobal(),
    })
    expect((w.get('input').element as HTMLInputElement).value).toMatch(/^[-−]42\.50$/)
    await w.setProps({ modelValue: '2400' })
    expect((w.get('input').element as HTMLInputElement).value).toBe('+2,400.00')
  })

  it('UX-DESIGN-SYSTEM-AC8: OAmountInput emits a string, never a number', async () => {
    const w = input()
    await w.get('input').setValue('1234.5')
    await w.get('input').trigger('blur')
    const events = w.emitted('update:modelValue') as unknown[][]
    const last = events.at(-1)?.[0]
    expect(typeof last).toBe('string')
    expect(last).toBe('1234.50')
    expect(events.every(([v]) => typeof v !== 'number')).toBe(true)
    expect((w.get('input').element as HTMLInputElement).value).toBe('1,234.50')
  })

  it('UX-DESIGN-SYSTEM-AC19: in price mode, scale is free, typed decimals stay, zero is refused', async () => {
    const price = (modelValue: string | null = null) =>
      mount(OAmountInput, {
        props: { modelValue, commodity: eur, label: 'Price', price: true },
        global: testGlobal(),
      })
    const field = (w: VueWrapper) => w.get('input').element as HTMLInputElement
    const a = price()
    // The default currency is still shown by its code: "1 VWCE = [98.41] EUR".
    expect(a.get('.o-amount-input__affix').text()).toBe('EUR')
    await a.get('input').setValue('0.9234')
    await a.get('input').trigger('blur')
    expect(a.emitted('update:modelValue')?.at(-1)).toEqual(['0.9234'])
    expect(field(a).value).toBe('0.9234')
    const b = price()
    await b.get('input').setValue('98.50')
    await b.get('input').trigger('blur')
    expect(b.emitted('update:modelValue')?.at(-1)).toEqual(['98.50'])
    expect(field(b).value).toBe('98.50')
    for (const text of ['0', '-5', 'abc']) {
      const c = price()
      await c.get('input').setValue(text)
      await c.get('input').trigger('blur')
      expect(field(c).value).toBe(text)
      expect(c.emitted('update:modelValue')).toBeUndefined()
      expect(c.text()).toContain('Enter a price greater than zero.')
    }
    expect(field(price('1.087')).value).toBe('1.087')
  })

  it('validate() shows the error of invalid text before the field is left', async () => {
    const w = input()
    await w.get('input').trigger('focus')
    await w.get('input').setValue('abc')
    expect(w.text()).not.toContain("doesn't look like an amount")
    expect((w.vm as unknown as { validate: () => boolean }).validate()).toBe(false)
    await w.vm.$nextTick()
    expect(w.text()).toContain("doesn't look like an amount")
  })

  it('NFR-I18N-AC5: invalid input keeps the text and emits nothing', async () => {
    const w = input({ formats: 'de-DE' })
    await w.get('input').setValue('12.34,5')
    await w.get('input').trigger('blur')
    expect((w.get('input').element as HTMLInputElement).value).toBe('12.34,5')
    expect(w.emitted('update:modelValue')).toBeUndefined()
    expect(w.text()).toContain('1.234,50')
    expect(w.get('input').attributes('aria-invalid')).toBe('true')
  })

  it('a valid value reaches the model while typing, so a save without leaving the field sees it', async () => {
    const w = mount(OAmountInput, {
      props: { modelValue: '12.50', commodity: eur, label: 'Amount' },
      global: testGlobal({ format: { formats: 'de-DE' } }),
    })
    await w.get('input').trigger('focus')
    await w.get('input').setValue('125,00')
    expect(w.emitted('update:modelValue')?.at(-1)).toEqual(['125.00'])
    expect(w.emitted('update:valid')?.at(-1)).toEqual([true])
  })

  it('invalid text tells the parent the field is invalid, so a save can be refused', async () => {
    const w = mount(OAmountInput, {
      props: { modelValue: '12.50', commodity: eur, label: 'Amount' },
      global: testGlobal({ format: { formats: 'de-DE' } }),
    })
    await w.get('input').trigger('focus')
    await w.get('input').setValue('abc')
    expect(w.emitted('update:valid')?.at(-1)).toEqual([false])
    expect(w.emitted('update:modelValue')).toBeUndefined()
    await w.get('input').setValue('12,5')
    expect(w.emitted('update:valid')?.at(-1)).toEqual([true])
    expect(w.emitted('update:modelValue')?.at(-1)).toEqual(['12.50'])
  })

  it('too many decimals names the limit', async () => {
    const w = input({ formats: 'de-DE' })
    await w.get('input').setValue('12,345')
    await w.get('input').trigger('blur')
    expect(w.text()).toContain('at most 2 decimal places')
  })

  it('NFR-I18N-AC6: the preview shows the rounded result while typing', async () => {
    const w = input()
    await w.get('input').trigger('focus')
    await w.get('input').setValue('100/3')
    expect(w.text()).toContain('= 33.33 (rounded)')
    await w.get('input').trigger('blur')
    expect(w.emitted('update:modelValue')?.at(-1)).toEqual(['33.33'])
  })

  it('an empty field emits null; the affix shows the marker', async () => {
    const w = mount(OAmountInput, {
      props: { modelValue: '5.00', commodity: usd, label: 'Amount' },
      global: testGlobal(),
    })
    expect(w.text()).toContain('USD')
    await w.get('input').setValue('')
    await w.get('input').trigger('blur')
    expect(w.emitted('update:modelValue')?.at(-1)).toEqual([null])
  })

  it('NFR-I18N 4.10: a pasted value is parsed by the same rules', async () => {
    const w = input()
    await w.get('input').setValue('€1,234.50')
    await w.get('input').trigger('blur')
    expect(w.emitted('update:modelValue')?.at(-1)).toEqual(['1234.50'])
  })
})

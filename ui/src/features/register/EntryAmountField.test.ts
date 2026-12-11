import { cleanup, render, screen } from '@testing-library/vue'
import { afterEach, describe, expect, it } from 'vitest'
import type { AccountDto } from '@/api/generated/types'
import { testGlobal } from '@/test/global'
import { ACCOUNTS } from '@/test/shell'
import EntryAmountField from './EntryAmountField.vue'

afterEach(() => {
  cleanup()
})

describe('EntryAmountField', () => {
  it('FEAT-REGISTER-AC38: a keystroke reaches the amount before the row hears the field was touched', () => {
    // A browser runs microtasks between the listeners of a real keystroke. A change to the
    // form in an earlier listener re-renders the field, which puts the old text back before
    // the input reads the key: after QuickFill no key could change the amount.
    const order: string[] = []
    render(EntryAmountField, {
      props: {
        modelValue: { magnitude: '42.50', direction: 'minus' },
        commodity: { kind: 'currency', code: 'EUR', scale: 2 },
        register: ACCOUNTS.find((a) => a.id === 'checking') as AccountDto,
        expert: false,
        label: 'Amount',
        'onUpdate:modelValue': () => order.push('value'),
        onTouched: () => order.push('touched'),
      },
      global: testGlobal(),
    })
    const input = screen.getByLabelText<HTMLInputElement>('Amount')
    input.value = '20.00'
    input.dispatchEvent(new InputEvent('input', { bubbles: true, inputType: 'insertText' }))
    expect(order).toEqual(['value', 'touched'])
  })
})

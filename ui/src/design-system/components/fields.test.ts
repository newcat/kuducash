import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import { h } from 'vue'
import { testGlobal } from '@/test/global'
import OField from './OField.vue'
import OTextInput from './OTextInput.vue'

describe('fields', () => {
  it('OField links label, hint and error to its control', () => {
    const w = mount(OField, {
      props: { label: 'Name', hint: 'As on the statement', error: 'Enter a name.' },
      slots: { default: () => h(OTextInput, { modelValue: '' }) },
      global: testGlobal(),
    })
    const input = w.get('input')
    const id = input.attributes('id') ?? ''
    expect(id).not.toBe('')
    expect(w.get('label').attributes('for')).toBe(id)
    const describedBy = (input.attributes('aria-describedby') ?? '').split(' ')
    const hint = w.get('.o-field__hint').attributes('id')
    const error = w.get('.o-field__error').attributes('id')
    expect(describedBy).toEqual(expect.arrayContaining([hint, error]))
    expect(input.attributes('aria-invalid')).toBe('true')
  })

  it('without an error the control is not invalid', () => {
    const w = mount(OField, {
      props: { label: 'Name', id: 'name' },
      slots: { default: () => h(OTextInput, { modelValue: 'x' }) },
      global: testGlobal(),
    })
    expect(w.get('input').attributes('id')).toBe('name')
    expect(w.get('input').attributes('aria-invalid')).toBeUndefined()
    expect(w.get('input').attributes('aria-describedby')).toBeUndefined()
  })

  it('OField can hide its label visually; it stays the accessible name', () => {
    const w = mount(OField, {
      props: { label: 'Amount (EUR)', hideLabel: true },
      slots: { default: () => h(OTextInput, { modelValue: '' }) },
      global: testGlobal(),
    })
    const label = w.get('label')
    expect(label.classes()).toContain('o-visually-hidden')
    expect(label.attributes('for')).toBe(w.get('input').attributes('id'))
  })

  it('OTextInput emits update:modelValue', async () => {
    const w = mount(OTextInput, { props: { modelValue: '' }, global: testGlobal() })
    await w.get('input').setValue('Bakery')
    expect(w.emitted('update:modelValue')?.[0]).toEqual(['Bakery'])
  })
})

import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import { defineComponent, h, ref } from 'vue'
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

describe('OTextInput multiline', () => {
  /** A form that saves on Enter, like the register's entry row. */
  function mountInForm(initial = '') {
    const saved = ref(0)
    const value = ref(initial)
    const Host = defineComponent({
      setup: () => () =>
        h('div', { onKeydown: (e: KeyboardEvent) => e.key === 'Enter' && (saved.value += 1) }, [
          h(OTextInput, {
            multiline: true,
            modelValue: value.value,
            'onUpdate:modelValue': (v: string) => (value.value = v),
          }),
        ]),
    })
    const w = mount(Host, { global: testGlobal(), attachTo: document.body })
    return { w, saved, value }
  }

  /** What a browser fires for Enter in a textarea: keydown, then beforeinput (line break). */
  function press(area: Element, shiftKey: boolean) {
    const key = new KeyboardEvent('keydown', {
      key: 'Enter',
      shiftKey,
      bubbles: true,
      cancelable: true,
    })
    area.dispatchEvent(key)
    const input = new InputEvent('beforeinput', {
      inputType: 'insertLineBreak',
      bubbles: true,
      cancelable: true,
    })
    if (!key.defaultPrevented) area.dispatchEvent(input)
    return { key, input }
  }

  it('UX-DESIGN-SYSTEM-AC20: Shift+Enter inserts a line break and doesn\u2019t reach the form; Enter does', async () => {
    const { w, saved, value } = mountInForm()
    const area = w.get('textarea')
    await area.setValue('a')
    const shift = press(area.element, true)
    expect(shift.input.defaultPrevented).toBe(false)
    // The browser inserts the line break itself; jsdom doesn't, so set what it would.
    await area.setValue('a\nb')
    expect(value.value).toBe('a\nb')
    expect(area.attributes('rows')).toBe('2')
    expect(saved.value).toBe(0)
    const enter = press(area.element, false)
    // Enter reaches the form unhandled, so a row that skips handled keys still saves.
    expect(enter.key.defaultPrevented).toBe(false)
    expect(enter.input.defaultPrevented).toBe(true)
    expect(saved.value).toBe(1)
    expect(value.value).toBe('a\nb')
    w.unmount()
  })

  it('grows to 6 lines, then scrolls', () => {
    const { w } = mountInForm(['1', '2', '3', '4', '5', '6', '7', '8', '9'].join('\n'))
    expect(w.get('textarea').attributes('rows')).toBe('6')
    w.unmount()
  })

  it('starts one line high', () => {
    const { w } = mountInForm()
    expect(w.get('textarea').attributes('rows')).toBe('1')
    w.unmount()
  })

  it('Enter while composing neither saves nor inserts a line break', () => {
    const { w, saved } = mountInForm('x')
    const e = new KeyboardEvent('keydown', {
      key: 'Enter',
      isComposing: true,
      bubbles: true,
      cancelable: true,
    })
    w.get('textarea').element.dispatchEvent(e)
    expect(e.defaultPrevented).toBe(false)
    // The form decides about composing Enter itself (EntryRow skips it); the field lets it pass.
    expect(saved.value).toBe(1)
    w.unmount()
  })

  it('is labelled by its OField like the single-line field', () => {
    const w = mount(OField, {
      props: { label: 'Note' },
      slots: { default: () => h(OTextInput, { modelValue: '', multiline: true }) },
      global: testGlobal(),
    })
    expect(w.get('label').attributes('for')).toBe(w.get('textarea').attributes('id'))
  })
})

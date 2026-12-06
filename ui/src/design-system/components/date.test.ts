import { flushPromises, mount } from '@vue/test-utils'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it } from 'vitest'
import { testGlobal } from '@/test/global'
import ODate from './ODate.vue'
import ODateInput from './ODateInput.vue'

afterEach(() => {
  document.body.replaceChildren()
})

describe('ODate', () => {
  it('shows the short date with the long date as accessible text', () => {
    const w = mount(ODate, { props: { value: '2026-11-28' }, global: testGlobal() })
    expect(w.get('[aria-hidden="true"]').text()).toBe('11/28/2026')
    expect(w.get('.o-visually-hidden').text()).toBe('Saturday, November 28, 2026')
    expect(w.get('time').attributes('datetime')).toBe('2026-11-28')
  })
})

describe('ODateInput', () => {
  const mountInput = (modelValue: string | null) =>
    mount(ODateInput, {
      props: { modelValue, label: 'Date' },
      attachTo: document.body,
      global: testGlobal({ format: { formats: 'de-DE' } }),
    })

  it('NFR-I18N-AC9: ODateInput expands 47 to 1947', async () => {
    const w = mountInput('2026-11-28')
    const year = w.get('[data-reka-date-field-segment="year"]').element as HTMLElement
    year.focus()
    await userEvent.keyboard('47')
    await w.get('[data-reka-date-field-segment="year"]').trigger('blur')
    await flushPromises()
    expect(w.emitted('update:modelValue')?.at(-1)).toEqual(['1947-11-28'])
    w.unmount()
  })

  it('NFR-I18N-AC9: a pasted impossible date is an inline error', async () => {
    const w = mountInput(null)
    const paste = new Event('paste', { bubbles: true, cancelable: true }) as Event & {
      clipboardData: { getData: () => string }
    }
    paste.clipboardData = { getData: () => '31.02.2026' }
    w.get('[data-reka-date-field-segment="day"]').element.dispatchEvent(paste)
    await flushPromises()
    expect(w.text()).toContain("That isn't a valid date")
    expect(w.emitted('update:modelValue')).toBeUndefined()
    w.unmount()
  })

  it('a pasted ISO date sets the value', async () => {
    const w = mountInput(null)
    const paste = new Event('paste', { bubbles: true, cancelable: true }) as Event & {
      clipboardData: { getData: () => string }
    }
    paste.clipboardData = { getData: () => '2026-11-28' }
    w.get('[data-reka-date-field-segment="day"]').element.dispatchEvent(paste)
    await flushPromises()
    expect(w.emitted('update:modelValue')?.at(-1)).toEqual(['2026-11-28'])
    w.unmount()
  })
})

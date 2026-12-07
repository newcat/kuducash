import { cleanup, render, screen } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { flushPromises } from '@vue/test-utils'
import { afterEach, describe, expect, it } from 'vitest'
import { testGlobal } from '@/test/global'
import OCheckbox from './OCheckbox.vue'
import OCombobox from './OCombobox.vue'
import ORadioGroup from './ORadioGroup.vue'
import OSelect from './OSelect.vue'
import OSwitch from './OSwitch.vue'
import OTabs from './OTabs.vue'

afterEach(() => {
  // Unmount before emptying the body, so teleported content leaves cleanly.
  cleanup()
  document.body.replaceChildren()
})

describe('selection', () => {
  it('OCombobox virtualises above 200 options', async () => {
    const options = Array.from({ length: 1000 }, (_, i) => ({
      value: `a${String(i)}`,
      label: `Account ${String(i)}`,
    }))
    render(OCombobox, {
      props: { modelValue: null, options, label: 'Account' },
      global: testGlobal(),
    })
    await userEvent.click(screen.getByRole('combobox', { name: 'Account' }))
    await userEvent.keyboard('{ArrowDown}')
    const rendered = document.querySelectorAll('[role="option"]').length
    expect(rendered).toBeLessThan(100)
  })

  it('OCombobox filters, groups and selects', async () => {
    const r = render(OCombobox, {
      props: {
        modelValue: null,
        label: 'Category',
        options: [
          { value: 'food', label: 'Food', group: 'Expenses' },
          { value: 'rent', label: 'Rent', group: 'Expenses' },
          { value: 'salary', label: 'Salary', group: 'Income' },
        ],
      },
      global: testGlobal(),
    })
    await userEvent.type(screen.getByRole('combobox', { name: 'Category' }), 'sal')
    const options = screen.getAllByRole('option')
    expect(options.map((o) => o.textContent.trim())).toEqual(['Salary'])
    await userEvent.click(options[0] as HTMLElement)
    expect(r.emitted('update:modelValue')[0]).toEqual(['salary'])
  })

  it('OCombobox opened with a value lists every option, not only the chosen one', async () => {
    render(OCombobox, {
      props: {
        modelValue: 'rent',
        label: 'Category',
        options: [
          { value: 'food', label: 'Food' },
          { value: 'rent', label: 'Rent' },
          { value: 'salary', label: 'Salary' },
        ],
      },
      global: testGlobal(),
    })
    const box = screen.getByRole<HTMLInputElement>('combobox', { name: 'Category' })
    await flushPromises()
    expect(box.value).toBe('Rent')
    await userEvent.click(box)
    expect(screen.getAllByRole('option').map((o) => o.textContent.trim())).toEqual([
      'Food',
      'Rent',
      'Salary',
    ])
  })

  it('OTabs uses manual activation', async () => {
    const r = render(OTabs, {
      props: {
        modelValue: 'a',
        tabs: [
          { value: 'a', label: 'General' },
          { value: 'b', label: 'Appearance' },
        ],
      },
      global: testGlobal(),
    })
    screen.getByRole('tab', { name: 'General' }).focus()
    await userEvent.keyboard('{ArrowRight}')
    expect(document.activeElement?.textContent.trim()).toBe('Appearance')
    expect(r.emitted('update:modelValue')).toBeUndefined()
    await userEvent.keyboard('{Enter}')
    expect(r.emitted('update:modelValue')[0]).toEqual(['b'])
  })

  it('OCheckbox supports the indeterminate state', () => {
    render(OCheckbox, {
      props: { modelValue: 'indeterminate', label: 'All' },
      global: testGlobal(),
    })
    expect(screen.getByRole('checkbox', { name: 'All' }).getAttribute('aria-checked')).toBe('mixed')
  })

  it('OSwitch, ORadioGroup and OSelect have accessible names', () => {
    render(OSwitch, { props: { modelValue: true, label: 'Compact' }, global: testGlobal() })
    expect(screen.getByRole('switch', { name: 'Compact' }).getAttribute('aria-checked')).toBe(
      'true',
    )
    render(ORadioGroup, {
      props: {
        modelValue: 'light',
        label: 'Theme',
        options: [
          { value: 'light', label: 'Light' },
          { value: 'dark', label: 'Dark' },
        ],
      },
      global: testGlobal(),
    })
    expect(screen.getByRole('radiogroup', { name: 'Theme' })).toBeTruthy()
    expect(screen.getByRole('radio', { name: 'Light' }).getAttribute('aria-checked')).toBe('true')
    render(OSelect, {
      props: { modelValue: 'en', label: 'Language', options: [{ value: 'en', label: 'English' }] },
      global: testGlobal(),
    })
    expect(screen.getByRole('combobox', { name: 'Language' }).textContent).toContain('English')
  })
})

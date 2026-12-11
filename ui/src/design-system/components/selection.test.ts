import { cleanup, fireEvent, render, screen } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { flushPromises } from '@vue/test-utils'
import { afterEach, describe, expect, it } from 'vitest'
import { testGlobal } from '@/test/global'
import OCheckbox from './OCheckbox.vue'
import { handledByOpenList } from './menu'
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

/** Types without yielding, so nothing scheduled for a later tick has run yet. */
function typeNow(el: HTMLElement, text: string) {
  ;(el as HTMLInputElement).value = text
  el.dispatchEvent(new Event('input', { bubbles: true }))
}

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

  it('OCombobox: Tab picks the highlighted option of an open list', async () => {
    const r = render(OCombobox, {
      props: {
        modelValue: null,
        label: 'Category',
        options: [
          { value: 'food', label: 'Food' },
          { value: 'salary', label: 'Salary' },
        ],
      },
      global: testGlobal(),
    })
    await userEvent.type(screen.getByRole('combobox', { name: 'Category' }), 'sal')
    await userEvent.tab()
    expect(r.emitted('update:modelValue')[0]).toEqual(['salary'])
  })

  it('OCombobox: Tab and Enter take the first match even before anything is highlighted', async () => {
    const r = render(OCombobox, {
      props: {
        modelValue: null,
        label: 'Category',
        options: [
          { value: 'food', label: 'Food' },
          { value: 'salary', label: 'Salary' },
        ],
      },
      global: testGlobal(),
    })
    const box = screen.getByRole('combobox', { name: 'Category' })
    // Synchronously: Reka's highlight of the first match waits for a later tick.
    await fireEvent.focus(box)
    typeNow(box, 'sal')
    box.dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab', bubbles: true }))
    expect(r.emitted('update:modelValue')[0]).toEqual(['salary'])
    r.unmount()
    const e = render(OCombobox, {
      props: { modelValue: null, label: 'Other', options: [{ value: 'food', label: 'Food' }] },
      global: testGlobal(),
    })
    const other = screen.getByRole('combobox', { name: 'Other' })
    typeNow(other, 'fo')
    other.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }))
    expect(e.emitted('update:modelValue')[0]).toEqual(['food'])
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

  it('OCombobox lists untilTyped options only when the query matches them', async () => {
    render(OCombobox, {
      props: {
        modelValue: null,
        label: 'Category',
        options: [
          { value: 'food', label: 'Food' },
          { value: 'old', label: 'Old savings', untilTyped: true, hint: 'Hidden' },
        ],
      },
      global: testGlobal(),
    })
    const box = screen.getByRole('combobox', { name: 'Category' })
    await userEvent.click(box)
    expect(screen.getAllByRole('option').map((o) => o.textContent.trim())).toEqual(['Food'])
    await userEvent.type(box, 'old')
    expect(screen.getAllByRole('option').map((o) => o.textContent.trim())).toEqual([
      'Old savingsHidden',
    ])
  })

  it('OCombobox offers create actions and emits create with the query', async () => {
    const r = render(OCombobox, {
      props: {
        modelValue: null,
        label: 'Category',
        options: [{ value: 'food', label: 'Food' }],
        create: (q: string) => (q === '' ? [] : [{ id: 'quick', label: `Create category '${q}'` }]),
      },
      global: testGlobal(),
    })
    await userEvent.type(screen.getByRole('combobox', { name: 'Category' }), 'Coffee')
    const options = screen.getAllByRole('option')
    expect(options.map((o) => o.textContent.trim())).toEqual(["Create category 'Coffee'"])
    await userEvent.click(options[0] as HTMLElement)
    expect(r.emitted('create')[0]).toEqual(['quick', 'Coffee'])
    expect(r.emitted('update:modelValue')).toBeUndefined()
  })

  it('FEAT-REGISTER-AC9: Tab past text that matches nothing runs no create action', async () => {
    const r = render(OCombobox, {
      props: {
        modelValue: null,
        label: 'Category',
        options: [{ value: 'food', label: 'Food' }],
        create: (q: string) => (q === '' ? [] : [{ id: 'quick', label: `Create category '${q}'` }]),
      },
      global: testGlobal(),
    })
    await userEvent.type(screen.getByRole('combobox', { name: 'Category' }), 'Coffee')
    await userEvent.tab()
    expect(r.emitted('create')).toBeUndefined()
    expect(r.emitted('update:modelValue')).toBeUndefined()
  })

  it('OCombobox freeText: typing updates the model; picking a suggestion sets it and emits pick', async () => {
    const r: ReturnType<typeof render> = render(OCombobox, {
      props: {
        modelValue: '',
        'onUpdate:modelValue': (v: string | null) => {
          void r.rerender({ modelValue: v })
        },
        label: 'Description',
        freeText: true,
        options: [{ value: 'REWE Markt', label: 'REWE Markt' }],
      },
      global: testGlobal(),
    })
    const box = screen.getByRole<HTMLInputElement>('combobox', { name: 'Description' })
    await userEvent.type(box, 'rew')
    expect(r.emitted('update:modelValue').at(-1)).toEqual(['rew'])
    await userEvent.click(screen.getByRole('option', { name: 'REWE Markt' }))
    expect(r.emitted('update:modelValue').at(-1)).toEqual(['REWE Markt'])
    expect(r.emitted('pick')[0]).toEqual(['REWE Markt'])
  })

  it('OCombobox freeText: Tab on a highlighted suggestion picks it', async () => {
    const r: ReturnType<typeof render> = render(OCombobox, {
      props: {
        modelValue: '',
        'onUpdate:modelValue': (v: string | null) => {
          void r.rerender({ modelValue: v })
        },
        label: 'Description',
        freeText: true,
        options: [{ value: 'REWE Markt', label: 'REWE Markt' }],
      },
      global: testGlobal(),
    })
    await userEvent.type(screen.getByRole('combobox', { name: 'Description' }), 'rew')
    await userEvent.keyboard('{ArrowDown}{Tab}')
    expect(r.emitted('pick')[0]).toEqual(['REWE Markt'])
  })

  it('OCombobox marks Enter and Esc of an open list for its parent', async () => {
    const seen: string[] = []
    const Parent = {
      components: { OCombobox },
      setup: () => ({
        seen,
        onKey: (e: KeyboardEvent) => {
          if (!handledByOpenList(e)) seen.push(e.key)
        },
        v: null,
      }),
      template: `<div @keydown="onKey"><OCombobox v-model="v" label="Category"
        :options="[{ value: 'food', label: 'Food' }]" /></div>`,
    }
    render(Parent, { global: testGlobal() })
    const box = screen.getByRole('combobox', { name: 'Category' })
    await userEvent.click(box)
    await userEvent.keyboard('{ArrowDown}{Enter}')
    await userEvent.click(box)
    await userEvent.keyboard('{Escape}')
    expect(box.getAttribute('aria-expanded')).toBe('false')
    expect(seen.filter((k) => k === 'Enter' || k === 'Escape')).toEqual([])
    // Closed: both reach the parent.
    box.focus()
    await userEvent.keyboard('{Enter}')
    expect(seen).toContain('Enter')
  })

  it("OCombobox freeText: Enter without suggestions isn't marked as the list's", async () => {
    const seen: string[] = []
    const Parent = {
      components: { OCombobox },
      setup: () => ({
        seen,
        onKey: (e: KeyboardEvent) => {
          if (!handledByOpenList(e)) seen.push(e.key)
        },
        v: '',
      }),
      template: `<div @keydown="onKey"><OCombobox v-model="v" label="Description" free-text :options="[]" /></div>`,
    }
    render(Parent, { global: testGlobal() })
    await userEvent.type(screen.getByRole('combobox', { name: 'Description' }), 'abc{Enter}')
    expect(seen).toContain('Enter')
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

  it('UX-DESIGN-SYSTEM-AC21: OCombobox and OSelect mark only the chosen option with a check', async () => {
    const options = [
      { value: 'food', label: 'Food' },
      { value: 'groceries', label: 'Groceries' },
      { value: 'rent', label: 'Rent' },
    ]
    render(OCombobox, {
      props: { modelValue: 'groceries', label: 'Category', options },
      global: testGlobal(),
    })
    await flushPromises()
    await userEvent.click(screen.getByRole('combobox', { name: 'Category' }))
    const checks = document.querySelectorAll('.o-option-check')
    expect(checks).toHaveLength(1)
    expect(checks[0]?.closest('[role="option"]')?.textContent.trim()).toBe('Groceries')
    cleanup()
    document.body.replaceChildren()

    render(OSelect, {
      props: { modelValue: 'groceries', label: 'Pick', options },
      global: testGlobal(),
    })
    await userEvent.click(screen.getByRole('combobox', { name: 'Pick' }))
    const selectChecks = document.querySelectorAll('.o-option-check')
    expect(selectChecks).toHaveLength(1)
    expect(selectChecks[0]?.closest('[role="option"]')?.textContent.trim()).toBe('Groceries')
  })

  it('UX-DESIGN-SYSTEM-AC21: one highlighted option at a time', async () => {
    render(OCombobox, {
      props: {
        modelValue: null,
        label: 'Category',
        options: [
          { value: 'food', label: 'Food' },
          { value: 'groceries', label: 'Groceries' },
          { value: 'rent', label: 'Rent' },
        ],
      },
      global: testGlobal(),
    })
    await userEvent.click(screen.getByRole('combobox', { name: 'Category' }))
    // Opening highlights the first option; each ArrowDown moves the one highlight on.
    await userEvent.keyboard('{ArrowDown}{ArrowDown}')
    const lit = document.querySelectorAll('[role="option"][data-highlighted]')
    expect(lit).toHaveLength(1)
    expect(lit[0]?.textContent.trim()).toBe('Rent')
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

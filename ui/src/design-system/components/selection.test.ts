import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { cleanup, fireEvent, render, screen } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { flushPromises, mount } from '@vue/test-utils'
import { SelectItem } from 'reka-ui'
import { afterEach, describe, expect, it } from 'vitest'
import { defineComponent, h, ref } from 'vue'
import { testGlobal } from '@/test/global'
import { stubLayout } from '@/test/shell'
import KCheckbox from './KCheckbox.vue'
import { handledByOpenList } from './menu'
import KCombobox from './KCombobox.vue'
import KRadioGroup from './KRadioGroup.vue'
import KSelect from './KSelect.vue'
import KSwitch from './KSwitch.vue'
import KTabs from './KTabs.vue'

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
  it('KCombobox virtualises above 200 options', async () => {
    const options = Array.from({ length: 1000 }, (_, i) => ({
      value: `a${String(i)}`,
      label: `Account ${String(i)}`,
    }))
    render(KCombobox, {
      props: { modelValue: null, options, label: 'Account' },
      global: testGlobal(),
    })
    await userEvent.click(screen.getByRole('combobox', { name: 'Account' }))
    await userEvent.keyboard('{ArrowDown}')
    const rendered = document.querySelectorAll('[role="option"]').length
    expect(rendered).toBeLessThan(100)
  })

  it('KCombobox filters, groups and selects', async () => {
    const r = render(KCombobox, {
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

  it('KCombobox: Tab picks the highlighted option of an open list', async () => {
    const r = render(KCombobox, {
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

  it('KCombobox: Tab and Enter take the first match even before anything is highlighted', async () => {
    const r = render(KCombobox, {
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
    const e = render(KCombobox, {
      props: { modelValue: null, label: 'Other', options: [{ value: 'food', label: 'Food' }] },
      global: testGlobal(),
    })
    const other = screen.getByRole('combobox', { name: 'Other' })
    typeNow(other, 'fo')
    other.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }))
    expect(e.emitted('update:modelValue')[0]).toEqual(['food'])
  })

  it('KCombobox opened with a value lists every option, not only the chosen one', async () => {
    render(KCombobox, {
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

  it('KCombobox lists untilTyped options only when the query matches them', async () => {
    render(KCombobox, {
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

  it('KCombobox offers create actions and emits create with the query', async () => {
    const r = render(KCombobox, {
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
    const r = render(KCombobox, {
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

  it('KCombobox freeText: typing updates the model; picking a suggestion sets it and emits pick', async () => {
    const r: ReturnType<typeof render> = render(KCombobox, {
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

  it('KCombobox freeText: Tab on a highlighted suggestion picks it', async () => {
    const r: ReturnType<typeof render> = render(KCombobox, {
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

  it('KCombobox marks Enter and Esc of an open list for its parent', async () => {
    const seen: string[] = []
    const Parent = {
      components: { KCombobox },
      setup: () => ({
        seen,
        onKey: (e: KeyboardEvent) => {
          if (!handledByOpenList(e)) seen.push(e.key)
        },
        v: null,
      }),
      template: `<div @keydown="onKey"><KCombobox v-model="v" label="Category"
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

  it("KCombobox freeText: Enter without suggestions isn't marked as the list's", async () => {
    const seen: string[] = []
    const Parent = {
      components: { KCombobox },
      setup: () => ({
        seen,
        onKey: (e: KeyboardEvent) => {
          if (!handledByOpenList(e)) seen.push(e.key)
        },
        v: '',
      }),
      template: `<div @keydown="onKey"><KCombobox v-model="v" label="Description" free-text :options="[]" /></div>`,
    }
    render(Parent, { global: testGlobal() })
    await userEvent.type(screen.getByRole('combobox', { name: 'Description' }), 'abc{Enter}')
    expect(seen).toContain('Enter')
  })

  it('KTabs uses manual activation', async () => {
    const r = render(KTabs, {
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

  it('KTabs names its tablist with the label prop', () => {
    render(KTabs, {
      props: { modelValue: 'a', label: 'Reports', tabs: [{ value: 'a', label: 'General' }] },
      global: testGlobal(),
    })
    expect(screen.getByRole('tablist', { name: 'Reports' })).toBeTruthy()
  })

  it('KCheckbox supports the indeterminate state', () => {
    render(KCheckbox, {
      props: { modelValue: 'indeterminate', label: 'All' },
      global: testGlobal(),
    })
    expect(screen.getByRole('checkbox', { name: 'All' }).getAttribute('aria-checked')).toBe('mixed')
  })

  it('UX-DESIGN-SYSTEM-AC21: KCombobox and KSelect mark only the chosen option with a check', async () => {
    const options = [
      { value: 'food', label: 'Food' },
      { value: 'groceries', label: 'Groceries' },
      { value: 'rent', label: 'Rent' },
    ]
    render(KCombobox, {
      props: { modelValue: 'groceries', label: 'Category', options },
      global: testGlobal(),
    })
    await flushPromises()
    await userEvent.click(screen.getByRole('combobox', { name: 'Category' }))
    const checks = document.querySelectorAll('.k-option-check')
    expect(checks).toHaveLength(1)
    expect(checks[0]?.closest('[role="option"]')?.textContent.trim()).toBe('Groceries')
    cleanup()
    document.body.replaceChildren()

    render(KSelect, {
      props: { modelValue: 'groceries', label: 'Pick', options },
      global: testGlobal(),
    })
    await userEvent.click(screen.getByRole('combobox', { name: 'Pick' }))
    const selectChecks = document.querySelectorAll('.k-option-check')
    expect(selectChecks).toHaveLength(1)
    expect(selectChecks[0]?.closest('[role="option"]')?.textContent.trim()).toBe('Groceries')
  })

  it('KSelect mounts its options only while the list is open', async () => {
    // Reka mounts a closed list's items out of view; a long list then costs on every render.
    const options = Array.from({ length: 50 }, (_, i) => ({
      value: `v${String(i)}`,
      label: `Option ${String(i)}`,
    }))
    const wrapper = mount(KSelect, {
      props: { modelValue: 'v0', label: 'Pick', options },
      global: testGlobal(),
      attachTo: document.body,
    })
    await flushPromises()
    expect(wrapper.findAllComponents(SelectItem)).toHaveLength(0)
    expect(wrapper.text()).toContain('Option 0')
    await userEvent.click(screen.getByRole('combobox', { name: 'Pick' }))
    expect(screen.getAllByRole('option')).toHaveLength(50)
    wrapper.unmount()
  })

  it('KSelect: letters typed on the closed field pick the next option that starts with them', async () => {
    const months = ['January', 'February', 'March', 'April', 'May', 'June']
    const options = months.map((m) => ({ value: m.toLowerCase(), label: m }))
    const model = ref('january')
    const Host = defineComponent({
      setup: () => () =>
        h(KSelect, {
          modelValue: model.value,
          'onUpdate:modelValue': (v: string) => (model.value = v),
          label: 'Month',
          options,
        }),
    })
    render(Host, { global: testGlobal() })
    await flushPromises()
    const trigger = screen.getByRole('combobox', { name: 'Month' })
    trigger.focus()
    const user = userEvent.setup()
    await user.keyboard('m')
    expect(model.value).toBe('march')
    // The same letter again moves on to the next match, as in a native select.
    await user.keyboard('m')
    expect(model.value).toBe('may')
    expect(trigger.getAttribute('aria-expanded')).toBe('false')
    expect(trigger.textContent).toContain('May')
  })

  describe('UX-DESIGN-SYSTEM-AC24: lists fit their longest option', () => {
    /** The declarations of the one CSS rule with this selector, from a component's <style>. */
    function rule(file: string, selector: string): string {
      const css = readFileSync(resolve(import.meta.dirname, file), 'utf8')
        .replace(/\/\*[\s\S]*?\*\//g, '')
        .split('</style>')[0]
        ?.split('<style>')[1]
      const match = new RegExp(
        `(?:^|\\})\\s*${selector.replace('.', '\\.')}\\s*\\{([^}]*)\\}`,
      ).exec(css ?? '')
      if (!match) throw new Error(`no rule for ${selector} in ${file}`)
      // Prettier may break a long declaration over lines: compare without the breaks.
      return (match[1] ?? '').replace(/\s+/g, ' ').replace(/\( /g, '(').replace(/,? \)/g, ')')
    }
    const max = 'min(var(--k-popup-max-inline-size), var(--reka-%s-content-available-width))'

    it('the popup maximum width is a 28rem token', () => {
      const scale = readFileSync(resolve(import.meta.dirname, '../tokens/scale.css'), 'utf8')
      expect(scale).toContain('--k-popup-max-inline-size: 28rem;')
    })

    it('KSelect: at least the trigger wide, fits its content, capped by the maximum', () => {
      const css = rule('KSelect.vue', '.k-select__content')
      expect(css).toContain('min-inline-size: var(--reka-select-trigger-width);')
      expect(css).toContain('inline-size: max-content;')
      expect(css).toContain(`max-inline-size: ${max.replace('%s', 'select')};`)
    })

    it('KCombobox: at least the trigger wide, fits its content, capped by the maximum', () => {
      const css = rule('KCombobox.vue', '.k-combobox__content')
      expect(css).toContain('min-inline-size: var(--reka-combobox-trigger-width);')
      expect(css).toContain('inline-size: max-content;')
      expect(css).toContain(`max-inline-size: ${max.replace('%s', 'combobox')};`)
    })

    it('a virtualised KCombobox list takes the maximum width, as unrendered rows cannot be measured', async () => {
      const css = rule('KCombobox.vue', '.k-combobox__content--virtual')
      expect(css).toContain(`inline-size: ${max.replace('%s', 'combobox')};`)
      const options = Array.from({ length: 300 }, (_, i) => ({
        value: `a${String(i)}`,
        label: `Account ${String(i)}`,
      }))
      render(KCombobox, {
        props: { modelValue: null, options, label: 'Account' },
        global: testGlobal(),
      })
      await userEvent.click(screen.getByRole('combobox', { name: 'Account' }))
      expect(document.querySelector('.k-combobox__content--virtual')).not.toBeNull()
    })

    it('a short KCombobox list is not marked virtual, and both lists grow from the start edge', async () => {
      const options = [{ value: 'a', label: 'A very long account name indeed' }]
      render(KCombobox, {
        props: { modelValue: null, options, label: 'Account' },
        global: testGlobal(),
      })
      await userEvent.click(screen.getByRole('combobox', { name: 'Account' }))
      expect(document.querySelector('.k-combobox__content--virtual')).toBeNull()
      expect(document.querySelector('.k-combobox__content')?.getAttribute('data-align')).toBe(
        'start',
      )
      cleanup()
      document.body.replaceChildren()
      render(KSelect, {
        props: { modelValue: 'a', label: 'Pick', options },
        global: testGlobal(),
      })
      await userEvent.click(screen.getByRole('combobox', { name: 'Pick' }))
      expect(document.querySelector('.k-select__content')?.getAttribute('data-align')).toBe('start')
    })
  })

  it('UX-DESIGN-SYSTEM-AC21: one highlighted option at a time', async () => {
    render(KCombobox, {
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

  describe('tree options', () => {
    const tree = [
      { value: 'exp', label: 'Expenses', path: '', depth: 0, heading: true },
      { value: 'ins', label: 'Insurance', path: 'Expenses', depth: 1, heading: true },
      { value: 'liab', label: 'Liability', path: 'Expenses › Insurance', depth: 2 },
      { value: 'tools', label: 'Tools', path: 'Expenses', depth: 1 },
    ]
    const texts = () =>
      screen
        .getAllByRole('option')
        .map((o) => o.querySelector('.k-combobox__label')?.textContent.trim())

    it('UX-DESIGN-SYSTEM-AC22: browsing lists the tree; arrows skip headings; clicks on headings do nothing', async () => {
      const r = render(KCombobox, {
        props: { modelValue: null, label: 'Category', options: tree },
        global: testGlobal(),
      })
      await userEvent.click(screen.getByRole('combobox', { name: 'Category' }))
      expect(texts()).toEqual(['Expenses', 'Insurance', 'Liability', 'Tools'])
      const lit = () =>
        document.querySelector('[role="option"][data-highlighted]')?.getAttribute('aria-label')
      expect(lit()).toBe('Expenses › Insurance › Liability')
      await userEvent.keyboard('{ArrowDown}')
      expect(lit()).toBe('Expenses › Tools')
      await userEvent.click(screen.getByRole('option', { name: 'Expenses › Insurance' }))
      expect(r.emitted('update:modelValue')).toBeUndefined()
    })

    it('UX-DESIGN-SYSTEM-AC22: searching lists name and path, flat, without headings', async () => {
      render(KCombobox, {
        props: { modelValue: null, label: 'Category', options: tree },
        global: testGlobal(),
      })
      await userEvent.type(screen.getByRole('combobox', { name: 'Category' }), 'insur')
      const options = screen.getAllByRole('option')
      expect(options).toHaveLength(1)
      expect(options[0]?.getAttribute('aria-label')).toBe('Expenses › Insurance › Liability')
      expect(options[0]?.querySelector('.k-combobox__path')?.textContent).toBe(
        'Expenses › Insurance',
      )
    })

    it('UX-DESIGN-SYSTEM-AC22: Enter and Tab with text typed never take a heading', () => {
      const r = render(KCombobox, {
        props: { modelValue: null, label: 'Category', options: tree },
        global: testGlobal(),
      })
      const box = screen.getByRole('combobox', { name: 'Category' })
      typeNow(box, 'exp')
      box.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }))
      expect(r.emitted('update:modelValue')[0]).toEqual(['liab'])
    })

    it('UX-DESIGN-SYSTEM-AC23: the closed field shows the name, with the path as its title', async () => {
      render(KCombobox, {
        props: { modelValue: 'liab', label: 'Category', options: tree },
        global: testGlobal(),
      })
      await flushPromises()
      const box = screen.getByRole<HTMLInputElement>('combobox', { name: 'Category' })
      expect(box.value).toBe('Liability')
      expect(box.title).toBe('Expenses › Insurance › Liability')
    })

    it('UX-DESIGN-SYSTEM-AC23: a duplicate name adds its parent', async () => {
      render(KCombobox, {
        props: {
          modelValue: 's1',
          label: 'Category',
          options: [
            { value: 'w', label: 'Wohnen', path: '', depth: 0, heading: true },
            { value: 's1', label: 'Sonstiges', path: 'Wohnen', depth: 1 },
            { value: 'f', label: 'Freizeit', path: '', depth: 0, heading: true },
            { value: 's2', label: 'Sonstiges', path: 'Freizeit', depth: 1 },
          ],
        },
        global: testGlobal(),
      })
      await flushPromises()
      const box = screen.getByRole<HTMLInputElement>('combobox', { name: 'Category' })
      expect(box.value).toBe('Sonstiges (Wohnen)')
    })

    it('KCombobox: opening a chosen duplicate name offers no create action', async () => {
      render(KCombobox, {
        props: {
          modelValue: 's1',
          label: 'Category',
          create: (q: string) => (q === '' ? [] : [{ id: 'inline', label: `Create ${q}` }]),
          options: [
            { value: 'w', label: 'Wohnen', path: '', depth: 0, heading: true },
            { value: 's1', label: 'Sonstiges', path: 'Wohnen', depth: 1 },
            { value: 'f', label: 'Freizeit', path: '', depth: 0, heading: true },
            { value: 's2', label: 'Sonstiges', path: 'Freizeit', depth: 1 },
          ],
        },
        global: testGlobal(),
      })
      await flushPromises()
      await userEvent.click(screen.getByRole('combobox', { name: 'Category' }))
      expect(document.querySelector('.k-combobox__action')).toBeNull()
    })

    it("KCombobox: a hidden option's accessible name keeps its hint", async () => {
      render(KCombobox, {
        props: {
          modelValue: null,
          label: 'Category',
          options: [
            {
              value: 'old',
              label: 'Old',
              path: 'Assets',
              depth: 1,
              untilTyped: true,
              hint: 'Hidden',
            },
          ],
        },
        global: testGlobal(),
      })
      await userEvent.type(screen.getByRole('combobox', { name: 'Category' }), 'old')
      expect(screen.getByRole('option').getAttribute('aria-label')).toBe('Assets › Old, Hidden')
    })

    it('UX-DESIGN-SYSTEM-AC21: a heading under the pointer is never painted as highlighted', () => {
      // Reka highlights a disabled item under the pointer; jsdom applies no styles, so the
      // rule itself is checked: a highlight never paints an item that can't be chosen.
      const baseCss = readFileSync(resolve(import.meta.dirname, '../tokens/base.css'), 'utf8')
      const highlightRules = baseCss
        .replace(/\/\*[\s\S]*?\*\//g, '')
        .split('}')
        .map((r) => r.trim())
        .filter((r) => r.includes('[data-highlighted]'))
      expect(highlightRules.length).toBeGreaterThan(0)
      for (const rule of highlightRules) {
        const selectors = rule.slice(0, rule.indexOf('{')).split(',')
        for (const sel of selectors.filter((s) => s.includes('[data-highlighted]')))
          expect(sel).toContain(':not([data-disabled])')
      }
    })

    it('KCombobox: opening with a tree value lists the whole tree', async () => {
      render(KCombobox, {
        props: { modelValue: 'liab', label: 'Category', options: tree },
        global: testGlobal(),
      })
      await flushPromises()
      await userEvent.click(screen.getByRole('combobox', { name: 'Category' }))
      expect(screen.getAllByRole('option')).toHaveLength(4)
    })

    it('KCombobox: virtualised tree search uses two-line items', async () => {
      const options = [
        { value: 'top', label: 'Top', path: '', depth: 0, heading: true },
        ...Array.from({ length: 300 }, (_, i) => ({
          value: `a${String(i)}`,
          label: `Account ${String(i)}`,
          path: 'Top',
          depth: 1,
        })),
      ]
      const restore = stubLayout()
      try {
        render(KCombobox, {
          props: { modelValue: null, label: 'Account', options },
          global: testGlobal(),
        })
        await userEvent.type(screen.getByRole('combobox', { name: 'Account' }), 'account 1')
        const rendered = document.querySelectorAll('.k-combobox__item')
        expect(rendered.length).toBeGreaterThan(0)
        for (const o of rendered) expect(o.classList).toContain('k-combobox__item--two')
      } finally {
        restore()
      }
    })
  })

  it('KSwitch, KRadioGroup and KSelect have accessible names', () => {
    render(KSwitch, { props: { modelValue: true, label: 'Compact' }, global: testGlobal() })
    expect(screen.getByRole('switch', { name: 'Compact' }).getAttribute('aria-checked')).toBe(
      'true',
    )
    render(KRadioGroup, {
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
    render(KSelect, {
      props: { modelValue: 'en', label: 'Language', options: [{ value: 'en', label: 'English' }] },
      global: testGlobal(),
    })
    expect(screen.getByRole('combobox', { name: 'Language' }).textContent).toContain('English')
  })
})

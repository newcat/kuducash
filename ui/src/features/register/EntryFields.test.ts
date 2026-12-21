import { VueQueryPlugin } from '@tanstack/vue-query'
import { cleanup, render, screen } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { flushPromises } from '@vue/test-utils'
import { afterEach, describe, expect, it } from 'vitest'
import { defineComponent, h, ref } from 'vue'
import { clientKey } from '@/api'
import type { AccountDto, CommodityDto } from '@/api/generated/types'
import { createMockClient } from '@/api/mock'
import { createQueryClient } from '@/api/queries'
import { testGlobal } from '@/test/global'
import { ACCOUNTS } from '@/test/shell'
import EntryFields from './EntryFields.vue'
import { entryGrid } from './entry-layout'
import { newForm, type EntryFormState } from './entry-form'

const EUR: CommodityDto = {
  id: 'c-eur',
  namespace: 'CURRENCY',
  symbol: 'EUR',
  name: 'Euro',
  scale: 2,
  is_currency: true,
  isin: null,
  price_provider: null,
  provider_params: [],
}
const checking = ACCOUNTS.find((a) => a.id === 'checking') as AccountDto

afterEach(() => {
  cleanup()
})

/** Types without yielding, so the parent has not re-rendered in between. */
function typeNow(el: HTMLElement, text: string) {
  ;(el as HTMLInputElement).value = text
  el.dispatchEvent(new Event('input', { bubbles: true }))
}

/** Mounts the fields with their form in a ref, as EntryRow does. */
function mountFields(initial: Partial<EntryFormState> = {}, extra: Record<string, unknown> = {}) {
  const form = ref<EntryFormState>({
    ...newForm({ account: 'checking', date: '2026-03-01', defaultDirection: 'minus' }),
    ...initial,
  })
  const Host = defineComponent({
    setup: () => () =>
      h(EntryFields, {
        form: form.value,
        register: checking,
        accounts: ACCOUNTS,
        scope: new Set(['checking']),
        showNumber: false,
        expert: false,
        language: 'en',
        errors: {},
        warning: null,
        commodityOf: () => EUR,
        currency: EUR,
        ownConverted: false,
        needsConverted: () => false,
        quickFill: false,
        splitting: null,
        layout: 'stacked',
        grid: entryGrid(['date', 'description', 'category', 'status', 'amount', 'balance']),
        ...extra,
        onEdit: (fn: (f: EntryFormState) => EntryFormState) => {
          form.value = fn(form.value)
        },
      }),
  })
  const g = testGlobal()
  render(Host, {
    global: {
      ...g,
      plugins: [...g.plugins, [VueQueryPlugin, { queryClient: createQueryClient() }]],
      provide: { ...g.provide, [clientKey as symbol]: createMockClient({}) },
    },
  })
  return { form }
}

describe('EntryFields', () => {
  it('FEAT-REGISTER-AC46: the Category field lists headings, searches by path and shows the name', async () => {
    const cat = (id: string, name: string, parent: string | null, placeholder: boolean) => ({
      ...checking,
      id,
      name,
      parent,
      placeholder,
      class: 'expense' as const,
      kind: 'category' as const,
    })
    const { form } = mountFields(
      {},
      {
        accounts: [
          ...ACCOUNTS,
          cat('x-exp', 'Expenses', null, true),
          cat('x-ins', 'Insurance', 'x-exp', true),
          cat('x-liab', 'Liability', 'x-ins', false),
        ],
      },
    )
    const field = screen.getByRole<HTMLInputElement>('combobox', { name: 'Category' })
    await userEvent.click(field)
    const expenses = screen.getByRole('option', { name: 'Expenses' })
    const insurance = screen.getByRole('option', { name: 'Expenses › Insurance' })
    expect(expenses.getAttribute('aria-disabled')).toBe('true')
    expect(insurance.getAttribute('aria-disabled')).toBe('true')
    await userEvent.type(field, 'insur')
    const found = screen
      .getAllByRole('option')
      .filter((o) => !o.classList.contains('k-combobox__action'))
    expect(found).toHaveLength(1)
    expect(found[0]?.querySelector('.k-combobox__path')?.textContent).toBe('Expenses › Insurance')
    await userEvent.click(found[0] as HTMLElement)
    await flushPromises()
    expect(form.value.lines[0]?.account).toBe('x-liab')
    expect(field.value).toBe('Liability')
  })

  it('an edit builds on the form the parent holds now, even before it passed it down', () => {
    const { form } = mountFields()
    form.value = { ...form.value, number: '42' }
    // … and a field emits before the parent re-rendered.
    typeNow(screen.getByRole('textbox', { name: 'Description' }), 'IKEA')
    expect(form.value.number).toBe('42')
    expect(form.value.description).toBe('IKEA')
  })
})

describe('the Note field (FEAT-REGISTER 5.2.7)', () => {
  it('is collapsed behind "Add note" while the notes are empty, outside expert mode', () => {
    mountFields()
    expect(screen.getByRole('button', { name: 'Add note' })).toBeTruthy()
    expect(screen.queryByLabelText('Note')).toBeNull()
  })

  it('is open when the notes aren\u2019t empty, and edits the notes, touching them', () => {
    const { form } = mountFields({ notes: 'Weekly' })
    const note = screen.getByLabelText('Note')
    expect(note.tagName).toBe('TEXTAREA')
    expect((note as HTMLTextAreaElement).value).toBe('Weekly')
    typeNow(note, 'Weekly\nshop')
    expect(form.value.notes).toBe('Weekly\nshop')
    expect(form.value.touched).toContain('notes')
    expect(form.value.memo).toBe('')
  })

  it('is open in expert mode, also while the expert split editor is open', () => {
    mountFields({}, { expert: true, splitting: 'expert' })
    expect(screen.getByLabelText('Note')).toBeTruthy()
  })
})

import { VueQueryPlugin } from '@tanstack/vue-query'
import { cleanup, render, screen } from '@testing-library/vue'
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

describe('EntryFields', () => {
  it('an edit builds on the form the parent holds now, even before it passed it down', () => {
    const form = ref<EntryFormState>(
      newForm({ account: 'checking', date: '2026-03-01', defaultDirection: 'minus' }),
    )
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
          onEdit: (fn: (f: EntryFormState) => EntryFormState) => {
            form.value = fn(form.value)
          },
        }),
    })
    const g = testGlobal()
    const client = createMockClient({})
    render(Host, {
      global: {
        ...g,
        plugins: [...g.plugins, [VueQueryPlugin, { queryClient: createQueryClient() }]],
        provide: { ...g.provide, [clientKey as symbol]: client },
      },
    })
    // The parent changes the form (as opening the split editor does) …
    form.value = { ...form.value, number: '42' }
    // … and a field emits before the parent re-rendered.
    typeNow(screen.getByRole('textbox', { name: 'Description' }), 'IKEA')
    expect(form.value.number).toBe('42')
    expect(form.value.description).toBe('IKEA')
  })
})

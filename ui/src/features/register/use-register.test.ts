import { QueryClient, VueQueryPlugin } from '@tanstack/vue-query'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { defineComponent, h, ref } from 'vue'
import { beforeEach, describe, expect, it } from 'vitest'
import { clientKey } from '@/api/index'
import { createMockClient } from '@/api/mock'
import type { RegisterEntryDto, RegisterQueryDto } from '@/api/generated/types'
import { useRegisterFilters } from '@/stores/register-filters'
import { REGISTER_PAGE, useRegister } from './use-register'

const TOTAL = 10_000

function entry(i: number): RegisterEntryDto {
  return {
    transaction: {
      id: `t${String(i)}`,
      currency: 'eur',
      post_date: '2026-03-01',
      entered_at: '2026-03-01T00:00:00Z',
      number: null,
      description: `Row ${String(i)}`,
      notes: null,
      splits: [],
      void: null,
    },
    amounts: [{ amount: '-1.00', commodity: 'eur' }],
    balance: String(-i),
    status: 'not_reconciled',
    voided_amounts: [],
    lines: [],
    security: null,
  }
}

const query: RegisterQueryDto = {
  scope: { account: 'a', include_subaccounts: false },
  order: 'newest_first',
  sign: 'plain',
  filter: null,
}

function setup(total = TOTAL) {
  const offsets: number[] = []
  const client = createMockClient({
    register_page: (r) => {
      offsets.push(r.offset)
      const end = Math.min(r.offset + r.limit, total)
      const rows = []
      for (let i = r.offset; i < end; i++) rows.push(entry(i))
      return { total, matched: total, offset: r.offset, rows }
    },
  })
  const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  let result: ReturnType<typeof useRegister> | undefined
  const C = defineComponent({
    setup() {
      result = useRegister(ref(query))
      return () => h('div')
    },
  })
  mount(C, {
    global: {
      plugins: [[VueQueryPlugin, { queryClient }]],
      provide: { [clientKey as symbol]: client },
    },
  })
  return {
    offsets,
    queryClient,
    get r() {
      if (!result) throw new Error('not mounted')
      return result
    },
  }
}

describe('useRegister', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
  })

  it('fetches the first page, then only the pages around a new range', async () => {
    const s = setup()
    await flushPromises()
    expect(s.offsets).toEqual([0])
    expect(s.r.matched.value).toBe(TOTAL)
    expect(s.r.rows.value).toHaveLength(TOTAL)
    s.offsets.length = 0
    s.r.setRange(5000, 5040)
    await flushPromises()
    expect(s.offsets).toContain(4800)
    expect(s.offsets).toContain(5000)
    expect(s.offsets).not.toContain(0)
    expect(s.r.rows.value[5000]?.transaction.id).toBe('t5000')
  })

  it('keeps at most 8 pages', async () => {
    const s = setup()
    await flushPromises()
    for (let p = 0; p < 20; p++) {
      s.r.setRange(p * 2 * REGISTER_PAGE, p * 2 * REGISTER_PAGE + 10)
      await flushPromises()
    }
    const loaded = s.r.rows.value.filter((row) => row !== null).length
    expect(loaded).toBeLessThanOrEqual(8 * REGISTER_PAGE)
  })

  it('rows outside loaded pages are null', async () => {
    const s = setup()
    await flushPromises()
    expect(s.r.rows.value[0]?.transaction.id).toBe('t0')
    expect(s.r.rows.value[9000]).toBeNull()
  })

  it('refetches after invalidation and keeps the length', async () => {
    const s = setup()
    await flushPromises()
    s.offsets.length = 0
    await s.queryClient.invalidateQueries()
    await flushPromises()
    expect(s.offsets).toEqual([0])
    expect(s.r.rows.value).toHaveLength(TOTAL)
  })
})

describe('register filters', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
  })

  it('are kept per account and cleared one by one', () => {
    const f = useRegisterFilters()
    expect(f.get('a')).toEqual({
      period: 'all',
      custom: { from: null, to: null },
      text: '',
      status: null,
    })
    f.set('a', { ...f.get('a'), text: 'rewe' })
    expect(f.get('a').text).toBe('rewe')
    expect(f.get('b').text).toBe('')
    f.clear('a')
    expect(f.get('a').text).toBe('')
  })
})

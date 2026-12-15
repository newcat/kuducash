import { QueryClient, VueQueryPlugin } from '@tanstack/vue-query'
import { flushPromises, mount } from '@vue/test-utils'
import { defineComponent, h } from 'vue'
import { describe, expect, it } from 'vitest'
import type { AccountDto } from './generated/types'
import { clientKey } from './index'
import { createMockClient } from './mock'
import { KuduCashError } from './errors'
import { createQueryClient, retryPolicy, useAllAccounts } from './queries'

function account(n: number): AccountDto {
  return {
    id: `00000000-0000-0000-0000-${String(n).padStart(12, '0')}`,
    name: `A${String(n)}`,
    class: 'asset',
    kind: 'bank',
    commodity: 'c',
    parent: null,
    placeholder: false,
    hidden: false,
    code: null,
    description: null,
    notes: null,
    last_statement: null,
    pending_statement: null,
    statement_ref: null,
    csv_layout_saved: false,
    forget_csv_layout: false,
  }
}

describe('queries', () => {
  it('useAllAccounts loads every page of 500', async () => {
    const all = Array.from({ length: 700 }, (_, i) => account(i))
    const requests: { offset: number; limit: number }[] = []
    const client = createMockClient({
      list_accounts: (r) => {
        requests.push(r)
        return {
          total: all.length,
          offset: r.offset,
          rows: all.slice(r.offset, r.offset + r.limit),
        }
      },
    })
    let result: ReturnType<typeof useAllAccounts> | undefined
    const C = defineComponent({
      setup() {
        result = useAllAccounts()
        return () => h('div')
      },
    })
    mount(C, {
      global: {
        plugins: [[VueQueryPlugin, { queryClient: new QueryClient() }]],
        provide: { [clientKey as symbol]: client },
      },
    })
    await flushPromises()
    await flushPromises()
    expect(requests).toEqual([
      { offset: 0, limit: 500 },
      { offset: 500, limit: 500 },
    ])
    expect(result?.data.value).toHaveLength(700)
  })

  it('does not retry session or API errors, retries network errors', () => {
    expect(retryPolicy(0, new KuduCashError('session.idle'))).toBe(false)
    expect(retryPolicy(0, new KuduCashError('api.bad_request'))).toBe(false)
    expect(retryPolicy(0, KuduCashError.network())).toBe(true)
    expect(retryPolicy(2, KuduCashError.network())).toBe(false)
    expect(createQueryClient()).toBeInstanceOf(QueryClient)
  })
})

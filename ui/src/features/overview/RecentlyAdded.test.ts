import { VueQueryPlugin } from '@tanstack/vue-query'
import { cleanup, render, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { createPinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { computed, defineComponent, h } from 'vue'
import { createMemoryHistory, createRouter } from 'vue-router'
import { clientKey } from '@/api'
import { KuduCashError } from '@/api/errors'
import type { SearchResultRowDto } from '@/api/generated/types'
import { createMockClient, type MockHandlers } from '@/api/mock'
import { createQueryClient } from '@/api/queries'
import { formatKey } from '@/i18n/context'
import { createKuduCashI18n } from '@/i18n'
import { resultRow } from '@/features/search/testing'
import { EUR, settle, stubLayout } from '@/test/shell'
import RecentlyAdded from './RecentlyAdded.vue'
import { overviewHandlers } from './testing'

const TODAY = '2026-12-14'
const commodities = [
  {
    id: EUR,
    namespace: 'CURRENCY',
    symbol: 'EUR',
    name: 'Euro',
    scale: 2,
    is_currency: true,
    isin: null,
    price_provider: null,
    provider_params: [],
  },
]
const rows = (n: number): SearchResultRowDto[] =>
  Array.from({ length: n }, (_, i) =>
    resultRow('t' + String(i), 'Purchase ' + String(i), { open_account: 'acc' + String(i) }),
  )

let restore = () => {}
beforeEach(() => {
  restore = stubLayout()
})
afterEach(() => {
  cleanup()
  restore()
})

async function mountRecent(handlers: MockHandlers) {
  const client = createMockClient(
    {
      ...handlers,
      list_commodities: () => ({ total: 1, offset: 0, rows: commodities }),
    },
    'web',
  )
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [{ path: '/:p(.*)*', component: { render: () => null } }],
  })
  await router.push('/overview')
  const ctx = computed(() => ({
    language: 'en' as const,
    formats: 'en-GB',
    dateFormat: 'region' as const,
    firstDay: 'region' as const,
    defaultCurrency: 'EUR',
  }))
  const Host = defineComponent({ render: () => h(RecentlyAdded, { today: TODAY }) })
  const result = render(Host, {
    global: {
      plugins: [
        router,
        createPinia(),
        createKuduCashI18n('en'),
        [VueQueryPlugin, { queryClient: createQueryClient() }],
      ],
      provide: { [clientKey as symbol]: client, [formatKey as symbol]: ctx },
    },
  })
  await settle()
  return { ...result, router }
}

describe('RecentlyAdded', () => {
  it('FEAT-OVERVIEW-AC9: 10 rows, the back-dated one first; Enter opens its transaction; Show all transactions opens Search with no criteria', async () => {
    const data = rows(10)
    data[0] = { ...data[0]!, post_date: '2026-01-02' } // back-dated, but added last
    const { router } = await mountRecent(overviewHandlers({ recent: data }))
    expect(screen.getByRole('heading', { name: 'Recently added' })).toBeTruthy()
    // The table is virtualised: how many rows are drawn depends on the measured viewport, so the
    // ten rows are counted by the grid's own row count (header + 10).
    expect(screen.getByRole('grid').getAttribute('aria-rowcount')).toBe('11')
    const body = screen.getAllByRole('row').slice(1)
    expect(within(body[0]!).getByText('Purchase 0')).toBeTruthy()

    const user = userEvent.setup()
    screen.getByRole('grid').focus()
    await user.keyboard('{Enter}')
    await settle()
    expect(router.currentRoute.value.path).toBe('/accounts/acc0/transactions/t0')

    await user.click(screen.getByRole('button', { name: 'Show all transactions' }))
    await settle()
    expect(router.currentRoute.value.path).toBe('/search')
    expect(router.currentRoute.value.query).toEqual({})
  })

  it('voided rows show the Voided badge', async () => {
    await mountRecent(overviewHandlers({ recent: [resultRow('v', 'Cancelled', { voided: true })] }))
    expect(screen.getByText('Voided')).toBeTruthy()
  })

  it('refetches_when_shown_again', async () => {
    let data = [resultRow('a', 'First')]
    const handlers = overviewHandlers({ recent_transactions: () => data })
    const first = await mountRecent(handlers)
    expect(screen.getByText('First')).toBeTruthy()
    first.unmount()
    data = [resultRow('b', 'Second')]
    await mountRecent(handlers)
    expect(screen.getByText('Second')).toBeTruthy()
    expect(screen.queryByText('First')).toBeNull()
  })

  it('error shows Try again', async () => {
    await mountRecent(overviewHandlers({ recent: new KuduCashError('internal') }))
    expect(screen.getByText("This section couldn't be loaded.")).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Try again' })).toBeTruthy()
  })
})

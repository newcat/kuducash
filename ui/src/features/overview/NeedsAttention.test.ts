import { VueQueryPlugin } from '@tanstack/vue-query'
import { cleanup, render, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { createPinia } from 'pinia'
import { afterEach, describe, expect, it } from 'vitest'
import { computed, defineComponent, h } from 'vue'
import { createMemoryHistory, createRouter } from 'vue-router'
import { clientKey } from '@/api'
import { KuduCashError } from '@/api/errors'
import type { OverviewAttentionDto, SearchResultRowDto } from '@/api/generated/types'
import { createMockClient, type MockHandlers } from '@/api/mock'
import { createQueryClient } from '@/api/queries'
import { formatKey } from '@/i18n/context'
import { createKuduCashI18n } from '@/i18n'
import { EUR, settle } from '@/test/shell'
import NeedsAttention from './NeedsAttention.vue'
import { noAttention, overviewHandlers } from './testing'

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
  {
    id: 'vwce-id',
    namespace: 'XETR',
    symbol: 'VWCE',
    name: 'VWCE',
    scale: 4,
    is_currency: false,
    isin: null,
    price_provider: null,
    provider_params: [],
  },
  {
    id: 'usd-id',
    namespace: 'CURRENCY',
    symbol: 'USD',
    name: 'USD',
    scale: 2,
    is_currency: true,
    isin: null,
    price_provider: null,
    provider_params: [],
  },
]
const row = (n: number, over: Partial<SearchResultRowDto> = {}): SearchResultRowDto => ({
  transaction: 't' + String(n),
  post_date: '2026-12-1' + String(5 + n),
  number: null,
  description: [{ text: 'Rent ' + String(n), marked: false }],
  notes: null,
  matched_line: null,
  from: [],
  to: [],
  amount: { amount: '-12.50', commodity: EUR },
  account_amounts: [],
  status: null,
  voided: false,
  upcoming: true,
  open_account: 'checking',
  ...over,
})
const full = (over: Partial<OverviewAttentionDto> = {}): OverviewAttentionDto => ({
  missing_prices: ['vwce-id'],
  stale_prices: [{ commodity: 'usd-id', age_days: 5 }],
  reconciliations: [{ account: 'checking', statement_date: '2026-11-30' }],
  coming_up_total: 4,
  coming_up: [row(0), row(1), row(2)],
  ...over,
})

afterEach(cleanup)

async function mountAttention(
  attention: OverviewAttentionDto | Error,
  handlers: MockHandlers = {},
) {
  const client = createMockClient(
    {
      ...overviewHandlers({ attention }),
      list_commodities: () => ({
        total: commodities.length,
        offset: 0,
        rows: commodities,
      }),
      ...handlers,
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
  const Host = defineComponent({ render: () => h(NeedsAttention, { today: TODAY }) })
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

const href = (name: RegExp | string) => screen.getByRole('link', { name }).getAttribute('href')

describe('NeedsAttention', () => {
  it('FEAT-OVERVIEW-AC4: missing price item, warning tone, Add a price goes to /prices?focus=<VWCE id>', async () => {
    const { container } = await mountAttention(full())
    expect(screen.getByRole('heading', { name: 'Needs attention' })).toBeTruthy()
    expect(screen.getByText('No price for VWCE, so your net worth is incomplete.')).toBeTruthy()
    expect(container.querySelectorAll('.k-inline-message--warning')).toHaveLength(1)
    expect(href('Add a price')).toBe('/prices?focus=vwce-id')
  })

  it('FEAT-OVERVIEW-AC5: stale item with Update prices to /prices, neutral tone', async () => {
    const { container } = await mountAttention(full())
    expect(screen.getByText('1 price is out of date: USD (5 days).')).toBeTruthy()
    expect(href('Update prices')).toBe('/prices')
    expect(container.querySelectorAll('.k-inline-message--warning')).toHaveLength(1)
  })

  it('FEAT-OVERVIEW-AC6: "Reconciling Checking (statement of 30 Nov 2026) isn\'t finished." with Continue to /accounts/<id>/reconcile', async () => {
    await mountAttention(full())
    expect(
      screen.getByText("Reconciling Checking (statement of 30 Nov 2026) isn't finished."),
    ).toBeTruthy()
    expect(href('Continue')).toBe('/accounts/checking/reconcile')
  })

  it('FEAT-OVERVIEW-AC6: reconciliations come in sidebar order, an account with a code first', async () => {
    const acct = (id: string, name: string, code: string | null) => ({
      id,
      name,
      class: 'asset' as const,
      kind: 'bank' as const,
      commodity: EUR,
      parent: null,
      placeholder: false,
      hidden: false,
      code,
      description: null,
      notes: null,
      last_statement: null,
      pending_statement: null,
      statement_ref: null,
      csv_layout_saved: false,
      forget_csv_layout: false,
    })
    const rows = [acct('a', 'Alpha', null), acct('z', 'Zeta', '100')]
    await mountAttention(
      full({
        reconciliations: [
          { account: 'a', statement_date: '2026-11-30' },
          { account: 'z', statement_date: '2026-11-30' },
        ],
      }),
      { list_accounts: (r) => ({ total: 2, offset: r.offset, rows }) },
    )
    const links = screen
      .getAllByRole('link', { name: 'Continue' })
      .map((l) => l.getAttribute('href'))
    expect(links).toEqual(['/accounts/z/reconcile', '/accounts/a/reconcile'])
  })

  it('FEAT-OVERVIEW-AC7: "4 transactions in the next 7 days", 3 sub-lines, Show all opens Search custom 2026-12-10..2026-12-16', async () => {
    const { router } = await mountAttention(full())
    expect(screen.getByText('4 transactions in the next 7 days')).toBeTruthy()
    const lines = screen.getAllByTestId('coming-up-line')
    expect(lines).toHaveLength(3)
    expect(within(lines[0]!).getByText('Rent 0')).toBeTruthy()
    expect(lines[0]!.textContent).toContain('€12.50')
    await userEvent.click(screen.getByRole('button', { name: 'Show all' }))
    await settle()
    expect(router.currentRoute.value.path).toBe('/search')
    expect(router.currentRoute.value.query).toMatchObject({
      period: 'custom',
      from: '2026-12-15',
      to: '2026-12-21',
    })
  })

  it('FEAT-OVERVIEW-AC7: a voided upcoming transaction shows the Voided badge', async () => {
    await mountAttention(full({ coming_up: [row(0, { voided: true })], coming_up_total: 1 }))
    expect(screen.getByText('Voided')).toBeTruthy()
  })

  it('FEAT-OVERVIEW-AC8: nothing needs attention → no heading, no list', async () => {
    await mountAttention(noAttention)
    expect(screen.queryByRole('heading', { name: 'Needs attention' })).toBeNull()
    expect(screen.queryByRole('list')).toBeNull()
  })

  it('items come in order missing, stale, reconciliation, coming up; actions are tabbable', async () => {
    await mountAttention(full())
    const items = screen.getAllByRole('listitem').filter((i) => i.hasAttribute('data-attention'))
    expect(items.map((i) => i.getAttribute('data-attention'))).toEqual([
      'missing',
      'stale',
      'reconciliation',
      'coming_up',
    ])
    const user = userEvent.setup()
    const names: string[] = []
    for (let i = 0; i < 4; i++) {
      await user.tab()
      names.push((document.activeElement?.textContent ?? '').trim())
    }
    expect(names).toEqual(['Add a price', 'Update prices', 'Continue', 'Show all'])
  })

  it('a failed query shows a message with Try again in place of the section', async () => {
    await mountAttention(new KuduCashError('internal'))
    expect(screen.getByText("This section couldn't be loaded.")).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Try again' })).toBeTruthy()
  })
})

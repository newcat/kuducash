import { VueQueryPlugin } from '@tanstack/vue-query'
import { render } from '@testing-library/vue'
import { flushPromises } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { vi } from 'vitest'
import { createMemoryHistory } from 'vue-router'
import App from '@/App.vue'
import { clientKey } from '@/api'
import { KuduCashError } from '@/api/errors'
import type { AccountDto, AccountClassDto, AccountKindDto } from '@/api/generated/types'
import type { KuduCashClient } from '@/api/client'
import { createMockClient, type MockHandlers } from '@/api/mock'
import { createQueryClient } from '@/api/queries'
import { createKuduCashI18n } from '@/i18n'
import { createFakePlatform } from '@/platform/fake'
import { platformKey, type Platform } from '@/platform/platform'
import { createKuduCashRouter, installShellGuards } from '@/shell/router'
import { useShellStore, WEB_BOOK_KEY } from '@/stores/shell'
import { flushDebounced } from './debounce'

export const BOOK = { book_id: 'book-1', name: 'Household', encrypted: true, format_version: 1 }
export const EUR = 'c-eur'

function acct(
  id: string,
  name: string,
  cls: AccountClassDto,
  kind: AccountKindDto,
  extra: Partial<AccountDto> = {},
): AccountDto {
  return {
    id,
    name,
    class: cls,
    kind,
    commodity: EUR,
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
    ...extra,
  }
}

/** The e2e book's accounts (make-e2e-book), with readable ids. */
export const ACCOUNTS: AccountDto[] = [
  acct('checking', 'Checking', 'asset', 'bank'),
  acct('savings', 'Savings', 'asset', 'bank'),
  acct('cash', 'Cash', 'asset', 'cash'),
  acct('aerzte', 'Ärzte', 'asset', 'bank'),
  acct('auto', 'Auto', 'asset', 'bank'),
  acct('bank10', 'Bank 10', 'asset', 'bank'),
  acct('bank2', 'Bank 2', 'asset', 'bank'),
  acct('card', 'Credit card', 'liability', 'credit_card'),
  acct('salary', 'Salary', 'income', 'category'),
  acct('food', 'Food', 'expense', 'category', { placeholder: true }),
  acct('groceries', 'Groceries', 'expense', 'category', { parent: 'food' }),
  acct('old', 'Old savings', 'asset', 'bank', { hidden: true }),
  acct('adjust', 'Adjustments', 'equity', 'other'),
  acct('opening', 'Opening balances', 'equity', 'opening_balance'),
]

/** Handlers for an open book; override any of them. */
export function openBookHandlers(over: MockHandlers = {}): MockHandlers {
  return {
    book_overview: () => ({
      book: BOOK,
      settings: {
        default_currency: EUR,
        fiscal_year_start: '01-01',
        price_policy: 'latest_on_or_before',
        stale_securities_days: 7,
        stale_currencies_days: 7,
      },
    }),
    list_accounts: (r) => ({
      total: ACCOUNTS.length,
      offset: r.offset,
      rows: ACCOUNTS.slice(r.offset, r.offset + r.limit),
    }),
    list_commodities: () => ({
      total: 1,
      offset: 0,
      rows: [
        {
          id: EUR,
          namespace: 'CURRENCY',
          symbol: 'EUR',
          name: 'Euro',
          scale: 2,
          is_currency: true,
        },
      ],
    }),
    sidebar_balances: () => ({
      total: 1,
      offset: 0,
      rows: [
        {
          account: 'checking',
          value: { kind: 'balance', money: { amount: '3180.25', commodity: EUR } },
        },
      ],
      net_worth: {
        status: 'exact',
        known: { amount: '3180.25', commodity: EUR },
        unconverted: [],
        prices_used: [],
      },
    }),
    // An empty register for every account; register tests override these.
    register_page: (r) => ({ total: 0, matched: 0, offset: r.offset, rows: [] }),
    register_summary: () => ({
      balance: [{ amount: '0.00', commodity: EUR }],
      cleared: [{ amount: '0.00', commodity: EUR }],
      including_upcoming: null,
      has_numbers: false,
      mixed: false,
    }),
    register_position_of: () => null,
    ...over,
  }
}

export const failWith =
  (code: string, params: Record<string, string> = {}) =>
  () => {
    throw new KuduCashError(code, params)
  }

/** Mounts the whole app on memory history, booted against `handlers`. */
export async function mountShell(
  opts: {
    handlers?: MockHandlers
    /** A client of its own instead of the mock built from `handlers`. */
    client?: KuduCashClient
    mode?: 'desktop' | 'web'
    path?: string
    platform?: Partial<Platform>
    /** Web: the file this tab unlocked earlier (sessionStorage); null for none. */
    webFile?: string | null
  } = {},
) {
  const mode = opts.mode ?? 'web'
  const webFile = opts.webFile === undefined ? 'household.kuducash' : opts.webFile
  if (mode === 'web' && webFile !== null) sessionStorage.setItem(WEB_BOOK_KEY, webFile)
  const pinia = createPinia()
  setActivePinia(pinia)
  // Typed as the mock: tests that pass a client of their own don't read `calls`.
  // A desktop window asks once whether it was made for a book; by default it wasn't.
  const handlers = {
    window_start: () => ({ pending_path: null, import: false, import_path: null }),
    ...(opts.handlers ?? openBookHandlers()),
  }
  const client = (opts.client ?? createMockClient(handlers, mode)) as ReturnType<
    typeof createMockClient
  >
  const router = createKuduCashRouter(createMemoryHistory())
  const shell = useShellStore(pinia)
  shell.attach(client, router)
  installShellGuards(router, shell, mode)
  const platform = createFakePlatform({ mode, ...opts.platform })
  const i18n = createKuduCashI18n('en')
  const queryClient = createQueryClient()
  void shell.boot()
  // Navigate before installing the router: installing it starts a navigation of its own.
  await router.push(opts.path ?? '/')
  const result = render(App, {
    global: {
      plugins: [pinia, router, i18n, [VueQueryPlugin, { queryClient }]],
      provide: { [clientKey as symbol]: client, [platformKey as symbol]: platform },
    },
  })
  await router.isReady()
  await settle()
  return { ...result, router, shell, client, platform, i18n, queryClient }
}

/** Lets lazy routes, queries and microtasks finish. */
export async function settle(): Promise<void> {
  for (let i = 0; i < 6; i++) {
    flushDebounced()
    await vi.dynamicImportSettled()
    await flushPromises()
    await new Promise((r) => setTimeout(r, 0))
  }
}

/**
 * jsdom has no layout: virtualised lists (the account tree) measure their scroller as 0 px and
 * render nothing. This gives every element a 640 px tall box until `restore` is called.
 */
export function stubLayout(height = 640): () => void {
  const rect = vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockReturnValue({
    x: 0,
    y: 0,
    top: 0,
    left: 0,
    bottom: height,
    right: 260,
    width: 260,
    height,
    toJSON: () => ({}),
  })
  const offset = vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockReturnValue(height)
  const offsetW = vi.spyOn(HTMLElement.prototype, 'offsetWidth', 'get').mockReturnValue(260)
  const client = vi.spyOn(Element.prototype, 'clientHeight', 'get').mockReturnValue(height)
  const scroll = vi.spyOn(Element.prototype, 'scrollHeight', 'get').mockReturnValue(height)
  return () => {
    client.mockRestore()
    scroll.mockRestore()
    rect.mockRestore()
    offset.mockRestore()
    offsetW.mockRestore()
  }
}

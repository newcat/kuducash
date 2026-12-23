import {
  createRouter,
  createWebHistory,
  type RouteRecordRaw,
  type Router,
  type RouterHistory,
} from 'vue-router'
import type { MessageKey } from '@/i18n/msg'
import { lastReportRoute } from '@/features/reports/state'
import { useShellStore } from '@/stores/shell'

/** Which shell state a route belongs to; `any` routes are shown in every state. */
export type RouteState = 'open' | 'start' | 'unlock' | 'migration' | 'any'

declare module 'vue-router' {
  interface RouteMeta {
    state: RouteState
    titleKey?: MessageKey
    /** Rendered without the shell and without waiting for boot (the dev gallery). */
    bare?: boolean
    /** The view's command context (`view:<name>`), e.g. the register's commands. */
    view?: string
    /**
     * The view is mounted afresh when the path changes, e.g. from one provider to another,
     * instead of being reused with new params. For views that read their params once.
     */
    remount?: boolean
  }
}

const Empty = { render: () => null }

/** The app's routes (UX-APP-SHELL 4.1). Routes carry ids, never financial data. */
export function createKuduCashRouter(history: RouterHistory = createWebHistory()): Router {
  const routes: RouteRecordRaw[] = [
    { path: '/', component: Empty, meta: { state: 'any' } },
    {
      path: '/start',
      component: () => import('@/features/book/StartScreen.vue'),
      meta: { state: 'start', titleKey: 'shell.start.title' },
    },
    {
      path: '/start/create',
      component: () => import('@/features/book/create/SetupFlow.vue'),
      meta: { state: 'start', titleKey: 'setup.title' },
    },
    {
      // FEAT-IMPORT-GNUCASH 2: `?source=<id>` starts at step 2 with an import source.
      path: '/start/import',
      component: () => import('@/features/import-gnucash/ImportFlow.vue'),
      meta: { state: 'start', titleKey: 'import.title' },
    },
    {
      path: '/unlock',
      component: () => import('@/features/unlock/UnlockScreen.vue'),
      meta: { state: 'unlock', titleKey: 'shell.unlock.title' },
    },
    {
      path: '/migration',
      component: () => import('@/features/book/MigrationScreen.vue'),
      meta: { state: 'migration', titleKey: 'shell.migration.title' },
    },
    {
      path: '/overview',
      component: () => import('@/features/overview/OverviewView.vue'),
      meta: { state: 'open', titleKey: 'shell.area.overview' },
    },
    {
      path: '/accounts/:accountId',
      component: () => import('@/features/accounts/AccountView.vue'),
      meta: { state: 'open', titleKey: 'shell.account.title', view: 'register' },
    },
    {
      // M5 shows the account; FEAT-REGISTER opens the transaction.
      path: '/accounts/:accountId/transactions/:transactionId',
      component: () => import('@/features/accounts/AccountView.vue'),
      meta: { state: 'open', titleKey: 'shell.account.title', view: 'register' },
    },
    {
      // FEAT-RECONCILE 4.1: the reconcile view replaces the register.
      path: '/accounts/:accountId/reconcile',
      component: () => import('@/features/accounts/AccountView.vue'),
      meta: { state: 'open', titleKey: 'reconcile.title', view: 'reconcile' },
    },
    {
      // FEAT-IMPORT-BANK 2.1: the import view replaces the register, like reconcile.
      path: '/accounts/:accountId/import',
      name: 'account-import',
      component: () => import('@/features/accounts/AccountView.vue'),
      meta: { state: 'open', titleKey: 'import_bank.title', view: 'import' },
    },
    {
      path: '/history',
      component: () => import('@/features/history/BookHistoryView.vue'),
      meta: { state: 'open', titleKey: 'history.title', view: 'history' },
    },
    {
      path: '/history/entries/:seq(\\d+)',
      component: () => import('@/features/history/EntryView.vue'),
      meta: { state: 'open', titleKey: 'history.entry.title', view: 'history-entry' },
    },
    {
      // FEAT-HISTORY 2.1: the history of one transaction, account or price.
      path: '/history/:kind(transactions|accounts|prices)/:id',
      component: () => import('@/features/history/ItemHistoryView.vue'),
      meta: { state: 'open', titleKey: 'history.item.title', view: 'history-item' },
    },
    {
      // FEAT-SEARCH 2.1: the criteria except text and amounts are query parameters.
      path: '/search',
      component: () => import('@/features/search/SearchView.vue'),
      meta: { state: 'open', titleKey: 'search.title', view: 'search' },
    },
    {
      // FEAT-REPORTS-BASIC 1.2: `/reports` redirects to the report viewed last in this book. A
      // `beforeEnter`, not a `redirect`, because it runs after the shell guard, once the book is open.
      path: '/reports',
      component: Empty,
      meta: { state: 'open', titleKey: 'reports.title' },
      beforeEnter: () => {
        const shell = useShellStore()
        return shell.state.kind === 'open' ? lastReportRoute(shell.state.book.book_id) : '/overview'
      },
    },
    {
      path: '/reports/:report(net-worth|income-and-spending|where-the-money-goes|spending-over-time)',
      component: () => import('@/features/reports/ReportsView.vue'),
      meta: { state: 'open', titleKey: 'reports.title', view: 'reports' },
    },
    {
      // FEAT-PRICES 2: Update prices; `?focus=<commodity id>` focuses a row.
      path: '/prices',
      component: () => import('@/features/prices/UpdatePricesView.vue'),
      meta: { state: 'open', titleKey: 'prices.title', view: 'prices' },
    },
    {
      // FEAT-COMMODITIES 1: the securities of the book.
      path: '/securities',
      component: () => import('@/features/securities/SecuritiesView.vue'),
      meta: { state: 'open', titleKey: 'securities.title', view: 'securities' },
    },
    {
      path: '/prices/:commodityId',
      component: () => import('@/features/prices/PriceListView.vue'),
      meta: { state: 'open', titleKey: 'prices.title', view: 'price-list' },
    },
    {
      // FEAT-PRICE-PROVIDERS 1: the list is the Settings section; the editor and the guide are
      // views of their own. Before `/settings/:section?`, which would take `price-providers`.
      path: '/settings/price-providers',
      component: () => import('@/features/settings/SettingsView.vue'),
      meta: { state: 'open', titleKey: 'shell.settings' },
    },
    {
      path: '/settings/price-providers/new',
      component: () => import('@/features/price-providers/ProviderEditorView.vue'),
      meta: {
        state: 'open',
        titleKey: 'price_providers.title',
        view: 'price-provider',
        remount: true,
      },
    },
    {
      path: '/settings/price-providers/guide',
      component: () => import('@/features/price-providers/GuideView.vue'),
      meta: { state: 'open', titleKey: 'price_providers.guide' },
    },
    {
      path: '/settings/price-providers/:providerId',
      component: () => import('@/features/price-providers/ProviderEditorView.vue'),
      meta: {
        state: 'open',
        titleKey: 'price_providers.title',
        view: 'price-provider',
        remount: true,
      },
    },
    {
      path: '/settings/:section?',
      component: () => import('@/features/settings/SettingsView.vue'),
      meta: { state: 'open', titleKey: 'shell.settings' },
    },
  ]
  if (import.meta.env.VITE_GALLERY === 'true') {
    routes.push({
      path: '/_design',
      component: () => import('@/design-system/gallery/GalleryView.vue'),
      meta: { state: 'any', bare: true },
    })
  }
  routes.push({
    path: '/:pathMatch(.*)*',
    component: () => import('./NotFoundView.vue'),
    meta: { state: 'any', titleKey: 'shell.not_found.title' },
  })
  return createRouter({
    history,
    routes,
    // The main area scrolls, not the window; AppShell restores its position itself.
    scrollBehavior: (_to, _from, saved) => saved ?? { top: 0 },
  })
}

/**
 * Keeps routes in step with the shell state (plan decision 12). An open route without an open
 * book goes to unlock with `next` in web mode or when a book waits for its key; otherwise to
 * the start screen.
 */
export function installShellGuards(
  router: Router,
  shell: ReturnType<typeof useShellStore>,
  mode: 'desktop' | 'web',
): void {
  router.beforeEach(async (to) => {
    if (to.meta.bare) return true
    await shell.ready.promise
    const kind = shell.state.kind
    if (kind === 'fatal' || to.meta.state === 'any') {
      if (to.path === '/') return kind === 'open' ? '/overview' : '/start'
      return true
    }
    if (kind === 'open') return to.meta.state === 'open' ? true : '/overview'
    if (to.meta.state === 'open') {
      if (kind === 'migration') return '/migration'
      if (kind === 'unlock' || mode === 'web')
        return { path: '/unlock', query: { next: to.fullPath } }
      return '/start'
    }
    if (to.meta.state === 'migration' && kind !== 'migration') return '/start'
    return true
  })
}

import { VueQueryPlugin } from '@tanstack/vue-query'
import { render } from '@testing-library/vue'
import { createPinia, setActivePinia } from 'pinia'
import { createMemoryHistory } from 'vue-router'
import App from '@/App.vue'
import { clientKey } from '@/api'
import type { KuduCashClient } from '@/api/client'
import { createMockClient, type MockHandlers } from '@/api/mock'
import { createQueryClient } from '@/api/queries'
import { createKuduCashI18n } from '@/i18n'
import { createFakePlatform } from '@/platform/fake'
import { platformKey, type Platform } from '@/platform/platform'
import { createKuduCashRouter, installShellGuards } from '@/shell/router'
import { useShellStore, WEB_BOOK_KEY } from '@/stores/shell'
import { openBookHandlers } from './book'
import { settle } from './dom'

// Shell tests import the book and the helpers from here too. Tests of one component import
// them from './book' and './dom' instead, which doesn't load the whole app.
export * from './book'
export * from './dom'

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

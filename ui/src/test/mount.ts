import { VueQueryPlugin } from '@tanstack/vue-query'
import { render } from '@testing-library/vue'
import { createPinia, setActivePinia, type Pinia } from 'pinia'
import { computed, defineComponent, type Component } from 'vue'
import { createMemoryHistory } from 'vue-router'
import { clientKey } from '@/api'
import { createMockClient, type MockHandlers } from '@/api/mock'
import { createQueryClient } from '@/api/queries'
import { createKuduCashI18n } from '@/i18n'
import { formatContextFrom, formatKey } from '@/i18n/context'
import { createFakePlatform } from '@/platform/fake'
import { platformKey, type Platform } from '@/platform/platform'
import { createKuduCashRouter } from '@/shell/router'
import { usePrefsStore } from '@/stores/prefs'
import { openBookHandlers } from './book'
import { settle } from './dom'

const NoView = defineComponent({ render: () => null })

/**
 * Mounts one component as the open-book shell would host it, without the shell: the stores,
 * a router at `path`, the query client, a mock client over `handlers`, i18n, a fake platform
 * and the format context from the prefs. For tests of a component, dialog or view; the
 * shell's own behaviour (navigation chrome, global commands, boot) is `mountShell`'s.
 */
export async function mountComponent(
  component: Component,
  opts: {
    props?: Record<string, unknown>
    /** The core's answers; an open book by default. */
    handlers?: MockHandlers
    mode?: 'desktop' | 'web'
    /** The route the component is shown at. */
    path?: string
    platform?: Partial<Platform>
    /** The stores of an earlier mount, to mount the same view again (drafts survive a visit). */
    pinia?: Pinia
    /** The book's currency symbol, as the shell takes it from the book. */
    defaultCurrency?: string
  } = {},
) {
  const mode = opts.mode ?? 'web'
  const pinia = opts.pinia ?? createPinia()
  setActivePinia(pinia)
  const client = createMockClient(opts.handlers ?? openBookHandlers(), mode)
  const router = createKuduCashRouter(createMemoryHistory())
  // The app's routes, so paths and route params are the real ones, but nothing renders them:
  // without this, navigating would load each route's view and everything it imports.
  for (const route of router.getRoutes()) route.components = { default: NoView }
  await router.push(opts.path ?? '/overview')
  const prefs = usePrefsStore(pinia)
  const format = computed(() =>
    formatContextFrom(prefs.prefs, prefs.language, prefs.formats, opts.defaultCurrency ?? 'EUR'),
  )
  const platform = createFakePlatform({ mode, ...opts.platform })
  const i18n = createKuduCashI18n('en')
  const queryClient = createQueryClient()
  const result = render(component, {
    ...(opts.props === undefined ? {} : { props: opts.props }),
    global: {
      plugins: [pinia, router, i18n, [VueQueryPlugin, { queryClient }]],
      provide: {
        [clientKey as symbol]: client,
        [platformKey as symbol]: platform,
        [formatKey as symbol]: format,
      },
    },
  })
  await settle()
  return { ...result, router, client, platform, i18n, queryClient }
}

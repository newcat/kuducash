<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, provide, ref, watch, watchEffect } from 'vue'
import { useI18n } from 'vue-i18n'
import { RouterView, START_LOCATION, useRoute, useRouter } from 'vue-router'
import { useClient } from '@/api'
import type { AccountDto, CommodityDto } from '@/api/generated/types'
import { queryKeys } from '@/api/queries'
import { globalCommands } from '@/commands/global'
import { historyCommands } from '@/features/history/commands'
import { pricesCommands } from '@/features/prices/commands'
import { securitiesCommands } from '@/features/securities/commands'
import { cycleRegion, installKeyboard } from '@/commands/keyboard'
import { useCommandRegistry } from '@/commands/registry'
import CommandPalette from '@/commands/palette/CommandPalette.vue'
import ShortcutHelp from '@/commands/ShortcutHelp.vue'
import { useQueryClient } from '@tanstack/vue-query'
import { useToast } from '@/design-system/components/toast'
import { protectionCommands } from '@/features/protection/commands'
import { refreshDeviceStatus } from '@/features/protection/dialogs'
import { useConnectionStore } from '@/stores/connection'
import { useDraftsStore } from '@/stores/drafts'
import DiscardDraftsDialog from './DiscardDraftsDialog.vue'
import { installDesktopIdleLock, installWebIdleWarning } from './idle'
import { confirmDiscard, installSessionWatch, useFailureReport } from './session'
import { installUndo, useUndoRedo } from '@/commands/undo'
import { prefsCommands } from '@/features/settings/commands'
import { formatContextFrom, formatKey } from '@/i18n/context'
import { usePlatform } from '@/platform/platform'
import { usePrefsStore } from '@/stores/prefs'
import { useShellStore } from '@/stores/shell'
import { routeAfterOpen, writeBookState } from '@/stores/book-storage'
import { useRecentBooks } from '@/stores/recent'
import { openBookAt } from '@/features/book/open'
import {
  dropOnOpenWindow,
  importGnucashCommand,
  isKuduCashFile,
  sourceForPath,
} from '@/features/import-gnucash/commands'
import { dropStatement } from '@/features/import-bank/commands'
import { useTargetAccountDialog } from '@/features/import-bank/dialog'
import { statementEligible } from '@/features/import-bank/eligible'
import { announcement } from './announce'
import { installTabSync } from './tabs'
import FatalScreen from './FatalScreen.vue'
import { rememberFocus, requestFocus } from './focus'
import OpenLayout from './OpenLayout.vue'
import { documentTitle, windowTitle } from './title'

/** The shell (UX-APP-SHELL): one of five states, titles, focus and scroll across navigation. */
const shell = useShellStore()
const prefs = usePrefsStore()
const platform = usePlatform()
const router = useRouter()
const route = useRoute()
const { t } = useI18n()

const client = useClient()

// Sessions, drafts, connection and inactivity (UX-APP-SHELL 4, 11; NFR-SECURITY 3).
const queryClient = useQueryClient()
const stopSessionWatch = installSessionWatch(queryClient)
const connection = useConnectionStore()
if (platform.mode === 'web') connection.attach(client)
const drafts = useDraftsStore()
const report = useFailureReport()
const stopClose = platform.onCloseRequested(() => confirmDiscard())
const isOpen = computed(() => shell.state.kind === 'open')
let stopIdle: () => void = () => undefined
watch(
  isOpen,
  (open) => {
    stopIdle()
    stopIdle = () => undefined
    if (!open) return
    if (platform.mode === 'web') {
      stopIdle = installWebIdleWarning({
        client,
        toast: useToast(),
        t: (key) => t(key),
        // Like an idle lock, an ended session discards drafts without asking (UX-APP-SHELL 4.7).
        sessionLost: (e) => {
          drafts.discardAll()
          shell.sessionLost(e)
        },
      })
    } else {
      stopIdle = installDesktopIdleLock({
        minutes: computed(() => prefs.prefs.lockAfterMinutes),
        encrypted: computed(() => shell.state.kind === 'open' && shell.state.book.encrypted),
        // An idle lock discards drafts without asking (UX-APP-SHELL 4.7).
        lock: async () => {
          const reason = drafts.count > 0 ? 'drafts_discarded' : 'idle'
          const target = shell.target
          drafts.discardAll()
          try {
            await client.call('lock_book', {})
          } catch (e) {
            report(e)
            return
          }
          shell.idleLocked(reason, target)
        },
      })
    }
  },
  { immediate: true },
)

// Other tabs announce locks and unlocks (FEAT-UNLOCK 6.4).
const stopTabs = platform.mode === 'web' ? installTabSync() : () => undefined

// Desktop: a window made for a book, or a book the OS hands to this start-screen window
// (FEAT-BOOK-CREATE 4.4–4.5). Problems show on the start screen (UX-APP-SHELL-AC2).
const recent = useRecentBooks()
async function openPending(): Promise<void> {
  try {
    await shell.ready.promise
    const start = await client.call('window_start', {}, { background: true })
    // A window opened for the GnuCash import (FEAT-IMPORT-GNUCASH 1).
    if (start.import) {
      const source =
        start.import_path === null ? null : await sourceForPath(client, start.import_path)
      await router.push(
        source === null
          ? '/start/import'
          : { path: '/start/import', query: { source: source.source } },
      )
      return
    }
    const { pending_path } = start
    if (pending_path === null) return
    const problem = await openBookAt(pending_path, { client, router, shell, recent })
    if (problem) {
      shell.toStart()
      shell.openProblem = { path: pending_path, problem }
    }
  } catch (e) {
    report(e)
  }
}
let stopOpenPending: () => void = () => undefined
if (platform.mode === 'desktop') {
  void openPending()
  stopOpenPending = platform.onOpenPending(() => void openPending())
}

// Commands and the keyboard model (UX-APP-SHELL 5, 7).
const registry = useCommandRegistry()
const undo = useUndoRedo(() => shell.state.kind === 'open')
const unregister = registry.register(
  globalCommands({
    router,
    shell,
    client,
    platform,
    undo,
    report,
    cycleRegion: (backwards) => {
      cycleRegion(backwards, platform.mode)
    },
  }),
)
const unregisterImport = registry.register([
  importGnucashCommand({ router, shell, platform, report }),
])
// The open register's account when a statement can go into it (FEAT-IMPORT-BANK 1.4).
function registerAccount(): string | null {
  const id = route.params.accountId
  if (route.meta.view !== 'register' || typeof id !== 'string') return null
  const accounts = queryClient.getQueryData<AccountDto[]>(queryKeys.accounts) ?? []
  const commodities = queryClient.getQueryData<CommodityDto[]>(queryKeys.commodities) ?? []
  const a = accounts.find((x) => x.id === id)
  return a && statementEligible(a, commodities) ? a.id : null
}
// A GnuCash book dropped on a window with an open book starts the import in a new window
// (FEAT-IMPORT-GNUCASH 1.2); any other file is tried as a bank statement, which accepts every
// text file as CSV and so goes second (FEAT-IMPORT-CSV 1). The start screen handles its own
// drops.
const stopOpenDrop = platform.onFileDrop((paths) => {
  const path = paths[0]
  if (shell.state.kind !== 'open' || path === undefined || isKuduCashFile(path)) return
  void (async () => {
    if (await dropOnOpenWindow(path, { client, platform, report })) return
    const handled = await dropStatement(path, {
      client,
      router,
      registerAccount,
      ask: (source) => {
        useTargetAccountDialog().ask(source)
      },
      report,
    })
    if (!handled) useToast().show({ text: t('book.problem.not_a_kuducash_book') })
  })()
})
const unregisterPrefs = registry.register(prefsCommands(prefs))
const unregisterHistory = registry.register(historyCommands({ router, shell }))
const unregisterPrices = registry.register(pricesCommands({ router, shell }))
const unregisterSecurities = registry.register(securitiesCommands({ router, shell }))
const unregisterProtection = registry.register(
  protectionCommands({
    client,
    router,
    shell,
    mode: platform.mode,
    toast: (text) => useToast().show({ text }),
    t: (key) => t(key),
  }),
)
// The keychain state decides which protection commands apply (FEAT-BOOK-ENCRYPTION 10).
watch(
  () => (shell.state.kind === 'open' ? shell.state.book.book_id : null),
  (bookId) => {
    if (bookId !== null && platform.mode === 'desktop') void refreshDeviceStatus(client)
  },
  { immediate: true },
)
installUndo({ undo: () => undo.undo(), t: (key) => t(key) })
// A view with commands of its own names its context in `meta.view` (e.g. the register).
const currentView = (): string | null => route.meta.view ?? null
let stopKeyboard: () => void = () => undefined
onMounted(() => {
  stopKeyboard = installKeyboard({
    registry,
    platform,
    prefs,
    currentView,
    explain: (key) => useToast().show({ text: t(key) }),
  })
})

provide(
  formatKey,
  computed(() =>
    formatContextFrom(prefs.prefs, prefs.language, prefs.formats, shell.defaultCurrency),
  ),
)

// Titles (UX-APP-SHELL 9).
watchEffect(() => {
  document.title = documentTitle(shell.state, shell.viewTitle)
})
watchEffect(() => {
  if (platform.mode === 'desktop') platform.setWindowTitle(windowTitle(shell.state))
})

// State changes after the first navigation move the route; the guards settle that one.
let routed = false
void router.isReady().then(() => {
  routed = true
})
watch(
  () => shell.state,
  (s) => {
    if (!routed) return
    const here = route.meta.state
    if (s.kind === 'open' && here !== 'open') {
      void router.replace(routeAfterOpen(s.book.book_id, route.query.next))
    } else if (s.kind === 'unlock' && route.path !== '/unlock') {
      void router.replace({ path: '/unlock', query: s.next ? { next: s.next } : {} })
    } else if (s.kind === 'start' && here !== 'start' && here !== 'any') {
      void router.replace('/start')
    } else if (s.kind === 'migration' && route.path !== '/migration') {
      void router.replace('/migration')
    }
  },
)

// Back and forward restore scroll and focus (UX-APP-SHELL 4.2, 10.2); the main area scrolls,
// so its position is kept per route here rather than by the router's scrollBehavior.
const main = ref<HTMLElement | null>(null)
const scrolls = new Map<string, number>()
let popping = false
const stopListening = router.options.history.listen(() => {
  popping = true
})
const stopBefore = router.beforeEach((_to, from) => {
  if (from === START_LOCATION) return
  scrolls.set(from.fullPath, main.value?.scrollTop ?? 0)
  rememberFocus(from.fullPath)
})
const stopAfter = router.afterEach((to, from, failure) => {
  const pop = popping
  popping = false
  // The book's last view, to return to after the next open or unlock (UX-APP-SHELL 4.4).
  if (!failure && to.meta.state === 'open' && shell.state.kind === 'open')
    writeBookState(shell.state.book.book_id, { lastRoute: to.fullPath })
  if (failure || from === START_LOCATION) return
  void Promise.resolve().then(() => {
    if (main.value) main.value.scrollTop = pop ? (scrolls.get(to.fullPath) ?? 0) : 0
    requestFocus(
      pop
        ? { kind: 'restore', key: to.fullPath }
        : to.hash
          ? { kind: 'anchor', id: decodeURIComponent(to.hash.slice(1)) }
          : { kind: 'heading' },
    )
  })
})
onBeforeUnmount(() => {
  stopIdle()
  stopTabs()
  stopOpenPending()
  stopClose()
  stopSessionWatch()
  connection.detach()
  stopKeyboard()
  unregister()
  unregisterPrefs()
  unregisterImport()
  stopOpenDrop()
  unregisterHistory()
  unregisterPrices()
  unregisterSecurities()
  unregisterProtection()
  installUndo(null)
  stopListening()
  stopBefore()
  stopAfter()
})
</script>

<template>
  <OpenLayout v-if="shell.state.kind === 'open'" v-model:main="main" :book="shell.state.book" />
  <FatalScreen
    v-else-if="shell.state.kind === 'fatal'"
    :error="shell.state.error"
    @retry="shell.boot()"
  />
  <main v-else id="main" class="app-shell__plain" tabindex="-1">
    <!-- Not while the route is still an open one: its view would query a book that is gone. -->
    <RouterView v-if="route.meta.state !== 'open'" />
  </main>
  <CommandPalette v-if="shell.state.kind === 'open'" :view="currentView()" />
  <ShortcutHelp :view="currentView()" />
  <DiscardDraftsDialog />
  <div class="k-visually-hidden" aria-live="polite">{{ announcement }}</div>
</template>

<style scoped>
.app-shell__plain {
  box-sizing: border-box;
  min-block-size: 100%;
  max-inline-size: calc(var(--k-space-9) * 12);
  margin-inline: auto;
  padding: var(--k-space-9) var(--k-space-6);
}
.app-shell__plain:focus {
  outline: none;
}
</style>

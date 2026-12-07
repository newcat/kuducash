<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, provide, ref, watch, watchEffect } from 'vue'
import { useI18n } from 'vue-i18n'
import { RouterView, START_LOCATION, useRoute, useRouter } from 'vue-router'
import { useClient } from '@/api'
import { globalCommands } from '@/commands/global'
import { cycleRegion, installKeyboard } from '@/commands/keyboard'
import { useCommandRegistry } from '@/commands/registry'
import CommandPalette from '@/commands/palette/CommandPalette.vue'
import ShortcutHelp from '@/commands/ShortcutHelp.vue'
import { useQueryClient } from '@tanstack/vue-query'
import { useToast } from '@/design-system/components/toast'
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
import { announcement } from './announce'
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
const stopSessionWatch = installSessionWatch(useQueryClient())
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
          drafts.discardAll()
          try {
            await client.call('lock_book', {})
          } catch (e) {
            report(e)
            return
          }
          shell.idleLocked()
        },
      })
    }
  },
  { immediate: true },
)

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
const unregisterPrefs = registry.register(prefsCommands(prefs))
installUndo({ undo: () => undo.undo(), t: (key) => t(key) })
// M5 views have no commands of their own; FEAT specs add `meta.view`.
const currentView = (): string | null => null
let stopKeyboard: () => void = () => undefined
onMounted(() => {
  stopKeyboard = installKeyboard({ registry, platform, prefs, currentView })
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
      const next = route.query.next
      const safe = typeof next === 'string' && next.startsWith('/') && !next.startsWith('//')
      void router.replace(safe ? next : '/overview')
    } else if (s.kind === 'unlock' && route.path !== '/unlock') {
      void router.replace({ path: '/unlock', query: s.next ? { next: s.next } : {} })
    } else if (s.kind === 'start' && here === 'open') {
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
  if (failure || from === START_LOCATION) return
  void Promise.resolve().then(() => {
    if (main.value) main.value.scrollTop = pop ? (scrolls.get(to.fullPath) ?? 0) : 0
    requestFocus(pop ? { kind: 'restore', key: to.fullPath } : { kind: 'heading' })
  })
})
onBeforeUnmount(() => {
  stopIdle()
  stopClose()
  stopSessionWatch()
  connection.detach()
  stopKeyboard()
  unregister()
  unregisterPrefs()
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
    <RouterView />
  </main>
  <CommandPalette v-if="shell.state.kind === 'open'" :view="currentView()" />
  <ShortcutHelp :view="currentView()" />
  <DiscardDraftsDialog />
  <div class="o-visually-hidden" aria-live="polite">{{ announcement }}</div>
</template>

<style scoped>
.app-shell__plain {
  box-sizing: border-box;
  min-block-size: 100%;
  max-inline-size: calc(var(--o-space-9) * 12);
  margin-inline: auto;
  padding: var(--o-space-9) var(--o-space-6);
}
.app-shell__plain:focus {
  outline: none;
}
</style>

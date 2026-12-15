<script setup lang="ts">
import { PanelLeft } from '@lucide/vue'
import { DialogContent, DialogOverlay, DialogPortal, DialogRoot, DialogTitle } from 'reka-ui'
import { computed, onBeforeUnmount, onMounted, ref, watchEffect } from 'vue'
import { useI18n } from 'vue-i18n'
import { RouterView } from 'vue-router'
import type { BookInfoDto } from '@/api/generated/types'
import { useAllCommodities, useBookOverview } from '@/api/queries'
import KIconButton from '@/design-system/components/KIconButton.vue'
import KToastHost from '@/design-system/components/KToastHost.vue'
import AccountDialogHost from '@/features/accounts/AccountDialogHost.vue'
import TargetAccountDialogHost from '@/features/import-bank/TargetAccountDialogHost.vue'
import PriceDialogHost from '@/features/prices/PriceDialogHost.vue'
import StatementDialogHost from '@/features/reconcile/StatementDialogHost.vue'
import { usePrefsStore } from '@/stores/prefs'
import { NARROW_MAX, useShellStore } from '@/stores/shell'
import Sidebar from './Sidebar.vue'
import SidebarResize from './SidebarResize.vue'

/** An open book (UX-APP-SHELL 3): sidebar, main area, toasts. */
defineProps<{ book: BookInfoDto }>()
const main = defineModel<HTMLElement | null>('main', { default: null })
const { t } = useI18n()
const shell = useShellStore()
const prefs = usePrefsStore()

const overview = useBookOverview()
const commodities = useAllCommodities()
watchEffect(() => {
  const id = overview.data.value?.settings.default_currency
  const currency = commodities.data.value?.find((c) => c.id === id)
  shell.defaultCurrency = currency?.is_currency ? currency.symbol : null
})

// Narrow windows show the sidebar as a drawer (UX-APP-SHELL 3.5).
const width = ref(typeof window === 'undefined' ? 1280 : window.innerWidth)
const onResize = () => {
  width.value = window.innerWidth
}
onMounted(() => {
  window.addEventListener('resize', onResize)
})
onBeforeUnmount(() => {
  window.removeEventListener('resize', onResize)
})
const narrow = computed(() => width.value <= NARROW_MAX)
const inline = computed(() => !narrow.value && !shell.sidebarCollapsed)

const mainEl = ref<HTMLElement | null>(null)
watchEffect(() => {
  main.value = mainEl.value
})
function returnFocus(e: Event) {
  e.preventDefault()
  mainEl.value?.querySelector<HTMLElement>('[data-sidebar-toggle]')?.focus()
}
/**
 * Opening the drawer focuses the drawer itself (UX-APP-SHELL 10.3), not its first control: that
 * is the book menu's icon button, whose tooltip would open on focus and take the first Esc.
 */
function focusDrawer(e: Event) {
  e.preventDefault()
  ;(e.target as HTMLElement | null)?.focus()
}
function skipToMain(e: Event) {
  e.preventDefault()
  ;(mainEl.value?.querySelector<HTMLElement>('h1') ?? mainEl.value)?.focus()
}
</script>

<template>
  <div class="open-layout">
    <a href="#main" class="open-layout__skip" @click="skipToMain">{{ t('shell.skip_to_main') }}</a>
    <aside
      v-if="inline"
      data-region="sidebar"
      tabindex="-1"
      class="open-layout__sidebar"
      :style="{ inlineSize: `${String(prefs.prefs.sidebarWidth)}px` }"
    >
      <Sidebar :book="book" />
      <SidebarResize />
    </aside>
    <DialogRoot v-if="narrow" v-model:open="shell.drawerOpen">
      <DialogPortal>
        <DialogOverlay class="open-layout__scrim" />
        <DialogContent
          data-region="sidebar"
          class="open-layout__drawer"
          :aria-describedby="undefined"
          @open-auto-focus="focusDrawer"
          @close-auto-focus="returnFocus"
        >
          <DialogTitle class="k-visually-hidden">{{ t('shell.sidebar') }}</DialogTitle>
          <Sidebar :book="book" @navigate="shell.drawerOpen = false" />
        </DialogContent>
      </DialogPortal>
    </DialogRoot>
    <main id="main" ref="mainEl" data-region="main" class="open-layout__main" tabindex="-1">
      <div v-if="!inline" class="open-layout__bar">
        <KIconButton
          data-sidebar-toggle
          :icon="PanelLeft"
          :label="t('shell.toggle_sidebar')"
          shortcut="Mod+\"
          :aria-expanded="narrow ? shell.drawerOpen : false"
          @click="shell.toggleSidebar()"
        />
      </div>
      <RouterView />
      <KToastHost />
    </main>
    <AccountDialogHost />
    <StatementDialogHost />
    <PriceDialogHost />
    <TargetAccountDialogHost />
  </div>
</template>

<style scoped>
.open-layout {
  display: flex;
  block-size: 100%;
  background: var(--k-color-canvas);
}
.open-layout__skip {
  position: absolute;
  inset-block-start: var(--k-space-2);
  inset-inline-start: var(--k-space-2);
  z-index: var(--k-layer-toast);
  padding: var(--k-space-2) var(--k-space-4);
  border-radius: var(--k-radius-md);
  background: var(--k-color-surface-raised);
  color: var(--k-color-text);
}
/* Visible only on focus (UX-APP-SHELL 10.1). */
.open-layout__skip:not(:focus) {
  inline-size: 1px;
  block-size: 1px;
  padding: 0;
  overflow: hidden;
  clip-path: inset(100%);
  white-space: nowrap;
}
.open-layout__skip:focus {
  outline: var(--k-focus-ring);
  outline-offset: var(--k-focus-ring-offset);
}
.open-layout__sidebar {
  position: relative;
  outline-offset: calc(var(--k-focus-ring-offset) * -1);
  flex: none;
  min-block-size: 0;
  border-inline-end: 1px solid var(--k-color-border-subtle);
}
.open-layout__main {
  flex: 1;
  min-inline-size: 0;
  overflow: auto;
  padding: var(--k-space-6) var(--k-space-7);
  background: var(--k-color-surface);
}
.open-layout__main:focus:not(:focus-visible) {
  outline: none;
}
.open-layout__main:focus-visible {
  outline-offset: calc(var(--k-focus-ring-offset) * -1);
}
.open-layout__bar {
  margin-block-end: var(--k-space-3);
}
.open-layout__scrim {
  position: fixed;
  inset: 0;
  z-index: var(--k-layer-dialog);
  background: var(--k-color-scrim);
}
.open-layout__drawer {
  position: fixed;
  inset-block: 0;
  inset-inline-start: 0;
  z-index: var(--k-layer-dialog);
  inline-size: min(calc(var(--k-space-9) * 7), 100%);
  box-shadow: var(--k-shadow-dialog);
}
.open-layout__drawer:focus {
  outline: none;
}
</style>

<script setup lang="ts">
import { provide, ref } from 'vue'
import { clientKey } from '@/api'
import { createMockClient } from '@/api/mock'
import CommandPalette from '@/commands/palette/CommandPalette.vue'
import AccountTree from '@/shell/AccountTree.vue'
import SidebarDrawer from '@/shell/SidebarDrawer.vue'
import { useShellStore } from '@/stores/shell'
import { BOOK, openBookHandlers } from '@/test/book'
import KButton from '../../components/KButton.vue'

/**
 * The shell's own parts with a sample book (UX-DESIGN-SYSTEM 12): the account tree, the command
 * palette and the sidebar drawer, for the browser-only checks of the gallery.
 */
provide(clientKey, createMockClient(openBookHandlers()))
const shell = useShellStore()
// The palette and the sidebar read the open book from the shell store.
shell.opened(BOOK, null)
const drawer = ref(false)
</script>

<template>
  <section class="gallery-section" data-section="Shell">
    <h2>Shell</h2>
    <section class="gallery-component" data-component="AccountTree">
      <h3>AccountTree</h3>
      <div class="gallery-shell__tree">
        <AccountTree :book-id="BOOK.book_id" />
      </div>
    </section>
    <section class="gallery-component" data-component="CommandPalette">
      <h3>CommandPalette</h3>
      <div class="gallery-row">
        <KButton @click="shell.paletteOpen = true">Open palette</KButton>
      </div>
      <CommandPalette :view="null" />
    </section>
    <section class="gallery-component" data-component="SidebarDrawer">
      <h3>SidebarDrawer</h3>
      <div class="gallery-row"><KButton @click="drawer = true">Open drawer</KButton></div>
      <SidebarDrawer v-model:open="drawer" :book="BOOK" />
    </section>
  </section>
</template>

<style scoped>
.gallery-shell__tree {
  inline-size: calc(var(--k-space-9) * 7);
  max-inline-size: 100%;
}
</style>

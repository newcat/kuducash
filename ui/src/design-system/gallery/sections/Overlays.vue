<script setup lang="ts">
import { ref } from 'vue'
import KButton from '../../components/KButton.vue'
import KConfirmDialog from '../../components/KConfirmDialog.vue'
import KContextMenu from '../../components/KContextMenu.vue'
import KDialog from '../../components/KDialog.vue'
import KMenu from '../../components/KMenu.vue'
import KPopover from '../../components/KPopover.vue'
import { useToast } from '../../components/toast'
import type { MenuItem } from '../../components/menu'

const dialog = ref(false)
const confirm = ref(false)
const items: MenuItem[] = [
  { id: 'open', label: 'Open', run: () => undefined },
  { id: 'lock', label: 'Lock book', shortcut: 'Mod+Shift+L', run: () => undefined },
  { separator: true },
  { id: 'delete', label: 'Delete', danger: true, run: () => undefined },
  { id: 'disabled', label: 'Not available', disabled: true, run: () => undefined },
]
const { show } = useToast()
function toast() {
  show({ text: 'Deleted transaction', action: { label: 'Undo', run: () => undefined } })
}
</script>

<template>
  <section class="gallery-section" data-section="Overlays">
    <h2>Overlays</h2>
    <section class="gallery-component" data-component="KDialog">
      <h3>KDialog</h3>
      <div class="gallery-row"><KButton @click="dialog = true">Open dialog</KButton></div>
      <KDialog
        v-model:open="dialog"
        title="Rename book"
        description="The file name stays the same."
      >
        <p>Dialog content</p>
        <template #footer>
          <KButton @click="dialog = false">Cancel</KButton>
          <KButton variant="primary" @click="dialog = false">Rename</KButton>
        </template>
      </KDialog>
    </section>
    <section class="gallery-component" data-component="KConfirmDialog">
      <h3>KConfirmDialog</h3>
      <div class="gallery-row">
        <KButton variant="danger" @click="confirm = true">Discard drafts</KButton>
      </div>
      <KConfirmDialog
        :open="confirm"
        title="Discard drafts?"
        consequence="Unsaved drafts can't be restored."
        confirm-label="Discard"
        @confirm="confirm = false"
        @cancel="confirm = false"
      />
    </section>
    <section class="gallery-component" data-component="KMenu">
      <h3>KMenu</h3>
      <div class="gallery-row"><KMenu label="Actions menu" :items="items" /></div>
    </section>
    <section class="gallery-component" data-component="KContextMenu">
      <h3>KContextMenu</h3>
      <KContextMenu :items="items">
        <div class="overlays__target" tabindex="0">Right-click or Shift+F10 here</div>
      </KContextMenu>
    </section>
    <section class="gallery-component" data-component="KPopover">
      <h3>KPopover</h3>
      <KPopover label="Details">
        <template #trigger><KButton>Open popover</KButton></template>
        <p>Non-modal floating content.</p>
      </KPopover>
    </section>
    <section class="gallery-component" data-component="KToast">
      <h3>KToast</h3>
      <div class="gallery-row"><KButton @click="toast">Show toast</KButton></div>
    </section>
  </section>
</template>

<style scoped>
.overlays__target {
  padding: var(--k-space-5);
  border: 1px dashed var(--k-color-border-strong);
  border-radius: var(--k-radius-md);
}
</style>

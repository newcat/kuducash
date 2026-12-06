<script setup lang="ts">
import { ref } from 'vue'
import OButton from '../../components/OButton.vue'
import OConfirmDialog from '../../components/OConfirmDialog.vue'
import OContextMenu from '../../components/OContextMenu.vue'
import ODialog from '../../components/ODialog.vue'
import OMenu from '../../components/OMenu.vue'
import OPopover from '../../components/OPopover.vue'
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
    <section class="gallery-component" data-component="ODialog">
      <h3>ODialog</h3>
      <div class="gallery-row"><OButton @click="dialog = true">Open dialog</OButton></div>
      <ODialog
        v-model:open="dialog"
        title="Rename book"
        description="The file name stays the same."
      >
        <p>Dialog content</p>
        <template #footer>
          <OButton @click="dialog = false">Cancel</OButton>
          <OButton variant="primary" @click="dialog = false">Rename</OButton>
        </template>
      </ODialog>
    </section>
    <section class="gallery-component" data-component="OConfirmDialog">
      <h3>OConfirmDialog</h3>
      <div class="gallery-row">
        <OButton variant="danger" @click="confirm = true">Discard drafts</OButton>
      </div>
      <OConfirmDialog
        :open="confirm"
        title="Discard drafts?"
        consequence="Unsaved drafts can't be restored."
        confirm-label="Discard"
        @confirm="confirm = false"
        @cancel="confirm = false"
      />
    </section>
    <section class="gallery-component" data-component="OMenu">
      <h3>OMenu</h3>
      <div class="gallery-row"><OMenu label="Actions menu" :items="items" /></div>
    </section>
    <section class="gallery-component" data-component="OContextMenu">
      <h3>OContextMenu</h3>
      <OContextMenu :items="items">
        <div class="overlays__target" tabindex="0">Right-click or Shift+F10 here</div>
      </OContextMenu>
    </section>
    <section class="gallery-component" data-component="OPopover">
      <h3>OPopover</h3>
      <OPopover label="Details">
        <template #trigger><OButton>Open popover</OButton></template>
        <p>Non-modal floating content.</p>
      </OPopover>
    </section>
    <section class="gallery-component" data-component="OToast">
      <h3>OToast</h3>
      <div class="gallery-row"><OButton @click="toast">Show toast</OButton></div>
    </section>
  </section>
</template>

<style scoped>
.overlays__target {
  padding: var(--o-space-5);
  border: 1px dashed var(--o-color-border-strong);
  border-radius: var(--o-radius-md);
}
</style>

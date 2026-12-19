<script setup lang="ts">
import { DialogContent, DialogOverlay, DialogPortal, DialogRoot, DialogTitle } from 'reka-ui'
import { useI18n } from 'vue-i18n'
import type { BookInfoDto } from '@/api/generated/types'
import Sidebar from './Sidebar.vue'

/** The sidebar as a drawer in narrow windows (UX-APP-SHELL 3.5). */
defineProps<{ book: BookInfoDto }>()
const open = defineModel<boolean>('open', { required: true })
const emit = defineEmits<{ closeAutoFocus: [event: Event] }>()
const { t } = useI18n()

/**
 * Opening the drawer focuses the drawer itself (UX-APP-SHELL 10.3), not its first control: that
 * is the book menu's icon button, whose tooltip would open on focus and take the first Esc.
 */
function focusDrawer(e: Event) {
  e.preventDefault()
  ;(e.target as HTMLElement | null)?.focus()
}
</script>

<template>
  <DialogRoot v-model:open="open">
    <DialogPortal>
      <DialogOverlay class="sidebar-drawer__scrim" />
      <DialogContent
        data-region="sidebar"
        class="sidebar-drawer"
        :aria-describedby="undefined"
        @open-auto-focus="focusDrawer"
        @close-auto-focus="emit('closeAutoFocus', $event)"
      >
        <DialogTitle class="k-visually-hidden">{{ t('shell.sidebar') }}</DialogTitle>
        <Sidebar :book="book" @navigate="open = false" />
      </DialogContent>
    </DialogPortal>
  </DialogRoot>
</template>

<style scoped>
.sidebar-drawer__scrim {
  position: fixed;
  inset: 0;
  z-index: var(--k-layer-dialog);
  background: var(--k-color-scrim);
}
.sidebar-drawer {
  position: fixed;
  inset-block: 0;
  inset-inline-start: 0;
  z-index: var(--k-layer-dialog);
  inline-size: min(calc(var(--k-space-9) * 7), 100%);
  box-shadow: var(--k-shadow-dialog);
}
.sidebar-drawer:focus {
  outline: none;
}
</style>

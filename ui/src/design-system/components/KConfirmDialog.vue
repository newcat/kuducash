<script setup lang="ts">
import {
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogOverlay,
  AlertDialogPortal,
  AlertDialogRoot,
  AlertDialogTitle,
} from 'reka-ui'
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import KButton from './KButton.vue'

/**
 * Only for the irreversible operations of UX-PRINCIPLES P5; the allowed callers are
 * listed in scripts/check-confirm-usage.mjs (UX-DESIGN-SYSTEM-AC13).
 */
defineProps<{
  open: boolean
  title: string
  consequence: string
  confirmLabel: string
  /** The safe choice; "Cancel" unless the caller names a better one. */
  cancelLabel?: string
}>()
const emit = defineEmits<{ confirm: []; cancel: [] }>()
const { t } = useI18n()
const cancelEl = ref<{ $el: HTMLElement } | null>(null)

/** Esc, the cancel button and an outside click all close as cancel. */
function onOpenChange(open: boolean) {
  if (!open) emit('cancel')
}

/** The cancel button has initial focus. */
function focusCancel(e: Event) {
  e.preventDefault()
  cancelEl.value?.$el.focus()
}
</script>

<template>
  <AlertDialogRoot :open="open" @update:open="onOpenChange">
    <AlertDialogPortal>
      <AlertDialogOverlay class="k-dialog__scrim" />
      <AlertDialogContent class="k-dialog" @open-auto-focus="focusCancel">
        <AlertDialogTitle class="k-dialog__title">{{ title }}</AlertDialogTitle>
        <AlertDialogDescription class="k-dialog__description">{{
          consequence
        }}</AlertDialogDescription>
        <footer class="k-dialog__footer">
          <AlertDialogCancel as-child>
            <KButton ref="cancelEl">{{ cancelLabel ?? t('ds.confirm.cancel') }}</KButton>
          </AlertDialogCancel>
          <!-- Not AlertDialogAction: the caller closes the dialog once the action ran. -->
          <KButton variant="danger" @click="emit('confirm')">{{ confirmLabel }}</KButton>
        </footer>
      </AlertDialogContent>
    </AlertDialogPortal>
  </AlertDialogRoot>
</template>

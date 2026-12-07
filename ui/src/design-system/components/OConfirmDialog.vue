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
import OButton from './OButton.vue'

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
      <AlertDialogOverlay class="o-dialog__scrim" />
      <AlertDialogContent class="o-dialog" @open-auto-focus="focusCancel">
        <AlertDialogTitle class="o-dialog__title">{{ title }}</AlertDialogTitle>
        <AlertDialogDescription class="o-dialog__description">{{
          consequence
        }}</AlertDialogDescription>
        <footer class="o-dialog__footer">
          <AlertDialogCancel as-child>
            <OButton ref="cancelEl">{{ cancelLabel ?? t('ds.confirm.cancel') }}</OButton>
          </AlertDialogCancel>
          <!-- Not AlertDialogAction: the caller closes the dialog once the action ran. -->
          <OButton variant="danger" @click="emit('confirm')">{{ confirmLabel }}</OButton>
        </footer>
      </AlertDialogContent>
    </AlertDialogPortal>
  </AlertDialogRoot>
</template>

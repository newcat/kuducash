<script setup lang="ts">
import { CircleAlert, CircleCheck, Info, TriangleAlert, X } from '@lucide/vue'
import {
  ToastAction,
  ToastClose,
  ToastDescription,
  ToastProvider,
  ToastRoot,
  ToastViewport,
} from 'reka-ui'
import { useI18n } from 'vue-i18n'
import OIcon from './OIcon.vue'
import { useToast } from './toast'

const { t } = useI18n()
const { toasts, dismiss } = useToast()
const ICONS = { info: Info, success: CircleCheck, warning: TriangleAlert, danger: CircleAlert }
</script>

<template>
  <!-- Polite, non-blocking, bottom inline-end; F8 focuses the region (§11). -->
  <ToastProvider :label="t('ds.toast.region')" swipe-direction="right">
    <ToastRoot
      v-for="toast in toasts"
      :key="toast.id"
      type="background"
      class="o-toast"
      :duration="toast.durationMs"
      @update:open="(open: boolean) => open || dismiss(toast.id)"
    >
      <OIcon v-if="toast.tone" :icon="ICONS[toast.tone]" />
      <ToastDescription class="o-toast__text">{{ toast.text }}</ToastDescription>
      <ToastAction
        v-if="toast.action"
        as-child
        :alt-text="toast.action.label"
        @click="void toast.action.run()"
      >
        <button type="button" class="o-toast__action">{{ toast.action.label }}</button>
      </ToastAction>
      <ToastClose class="o-toast__close" :aria-label="t('ds.toast.dismiss')">
        <OIcon :icon="X" />
      </ToastClose>
    </ToastRoot>
    <ToastViewport class="o-toast-viewport" data-region="toasts" :hotkey="['F8']" />
  </ToastProvider>
</template>

<style>
.o-toast-viewport {
  position: fixed;
  inset-block-end: 0;
  inset-inline-end: 0;
  z-index: var(--o-layer-toast);
  display: flex;
  flex-direction: column;
  gap: var(--o-space-3);
  margin: 0;
  padding: var(--o-space-5);
  list-style: none;
}
.o-toast {
  display: flex;
  align-items: center;
  gap: var(--o-space-3);
  min-inline-size: calc(var(--o-space-9) * 4);
  padding: var(--o-space-4);
  border: 1px solid var(--o-color-border);
  border-radius: var(--o-radius-md);
  background: var(--o-color-surface-raised);
  color: var(--o-color-text);
  box-shadow: var(--o-shadow-dialog);
  animation: o-fade-in var(--o-duration-slow) var(--o-ease-standard);
}
.o-toast__text {
  flex: 1;
}
.o-toast__action {
  border: 0;
  background: transparent;
  color: var(--o-color-accent);
  font: inherit;
  font-weight: var(--o-weight-semibold);
  cursor: pointer;
}
.o-toast__close {
  display: grid;
  place-items: center;
  padding: var(--o-space-2);
  border: 0;
  border-radius: var(--o-radius-sm);
  background: transparent;
  color: var(--o-color-text-muted);
  cursor: pointer;
}
</style>

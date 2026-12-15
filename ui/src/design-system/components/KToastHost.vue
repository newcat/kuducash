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
import KIcon from './KIcon.vue'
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
      class="k-toast"
      :duration="toast.durationMs"
      @update:open="(open: boolean) => open || dismiss(toast.id)"
    >
      <KIcon v-if="toast.tone" :icon="ICONS[toast.tone]" />
      <ToastDescription class="k-toast__text">{{ toast.text }}</ToastDescription>
      <ToastAction
        v-if="toast.action"
        as-child
        :alt-text="toast.action.label"
        @click="void toast.action.run()"
      >
        <button type="button" class="k-toast__action">{{ toast.action.label }}</button>
      </ToastAction>
      <ToastClose class="k-toast__close" :aria-label="t('ds.toast.dismiss')">
        <KIcon :icon="X" />
      </ToastClose>
    </ToastRoot>
    <ToastViewport class="k-toast-viewport" data-region="toasts" :hotkey="['F8']" />
  </ToastProvider>
</template>

<style>
.k-toast-viewport {
  position: fixed;
  inset-block-end: 0;
  inset-inline-end: 0;
  z-index: var(--k-layer-toast);
  display: flex;
  flex-direction: column;
  gap: var(--k-space-3);
  margin: 0;
  padding: var(--k-space-5);
  list-style: none;
}
.k-toast {
  display: flex;
  align-items: center;
  gap: var(--k-space-3);
  min-inline-size: calc(var(--k-space-9) * 4);
  padding: var(--k-space-4);
  border: 1px solid var(--k-color-border);
  border-radius: var(--k-radius-md);
  background: var(--k-color-surface-raised);
  color: var(--k-color-text);
  box-shadow: var(--k-shadow-dialog);
  animation: k-fade-in var(--k-duration-slow) var(--k-ease-standard);
}
.k-toast__text {
  flex: 1;
}
.k-toast__action {
  border: 0;
  background: transparent;
  color: var(--k-color-accent);
  font: inherit;
  font-weight: var(--k-weight-semibold);
  cursor: pointer;
}
.k-toast__close {
  display: grid;
  place-items: center;
  padding: var(--k-space-2);
  border: 0;
  border-radius: var(--k-radius-sm);
  background: transparent;
  color: var(--k-color-text-muted);
  cursor: pointer;
}
</style>

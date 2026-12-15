<script setup lang="ts">
import { X } from '@lucide/vue'
import {
  DialogContent,
  DialogDescription,
  DialogOverlay,
  DialogPortal,
  DialogRoot,
  DialogTitle,
} from 'reka-ui'
import { useI18n } from 'vue-i18n'
import KIconButton from './KIconButton.vue'

defineProps<{ title: string; description?: string }>()
const open = defineModel<boolean>('open', { required: true })
const { t } = useI18n()
</script>

<template>
  <DialogRoot v-model:open="open">
    <DialogPortal>
      <DialogOverlay class="k-dialog__scrim" />
      <DialogContent class="k-dialog" v-bind="description ? {} : { 'aria-describedby': undefined }">
        <DialogTitle class="k-dialog__title">{{ title }}</DialogTitle>
        <DialogDescription v-if="description" class="k-dialog__description">
          {{ description }}
        </DialogDescription>
        <slot />
        <footer v-if="$slots.footer" class="k-dialog__footer"><slot name="footer" /></footer>
        <!-- Last in focus order, so initial focus lands on the dialog's own fields. -->
        <div class="k-dialog__close">
          <KIconButton :icon="X" :label="t('ds.dialog.close')" @click="open = false" />
        </div>
      </DialogContent>
    </DialogPortal>
  </DialogRoot>
</template>

<style>
/* Portalled content, so not scoped; the confirm dialog uses these classes too. */
.k-dialog__scrim {
  position: fixed;
  inset: 0;
  z-index: var(--k-layer-dialog);
  background: var(--k-color-scrim);
  animation: k-fade-in var(--k-duration-fast) linear;
}
.k-dialog {
  position: fixed;
  inset: 0;
  margin: auto;
  block-size: fit-content;
  max-block-size: calc(100% - var(--k-space-7));
  overflow: auto;
  z-index: var(--k-layer-dialog);
  display: flex;
  flex-direction: column;
  gap: var(--k-gap-stack);
  inline-size: min(calc(100% - var(--k-space-7)), calc(var(--k-space-9) * 8));
  padding: var(--k-space-6);
  border: 1px solid var(--k-color-border);
  border-radius: var(--k-radius-lg);
  background: var(--k-color-surface-raised);
  box-shadow: var(--k-shadow-dialog);
  animation: k-fade-in var(--k-duration-slow) var(--k-ease-standard);
}
.k-dialog__close {
  position: absolute;
  inset-block-start: var(--k-space-4);
  inset-inline-end: var(--k-space-4);
}
.k-dialog__title {
  margin: 0;
  padding-inline-end: var(--k-space-7);
  font-size: var(--k-text-lg);
  line-height: var(--k-text-lg-lh);
  font-weight: var(--k-weight-semibold);
}
.k-dialog__description {
  margin: 0;
  color: var(--k-color-text-muted);
}
.k-dialog__footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--k-space-3);
}
</style>

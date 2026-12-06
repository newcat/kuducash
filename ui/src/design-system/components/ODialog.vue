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
import OIconButton from './OIconButton.vue'

defineProps<{ title: string; description?: string }>()
const open = defineModel<boolean>('open', { required: true })
const { t } = useI18n()
</script>

<template>
  <DialogRoot v-model:open="open">
    <DialogPortal>
      <DialogOverlay class="o-dialog__scrim" />
      <DialogContent class="o-dialog" v-bind="description ? {} : { 'aria-describedby': undefined }">
        <DialogTitle class="o-dialog__title">{{ title }}</DialogTitle>
        <DialogDescription v-if="description" class="o-dialog__description">
          {{ description }}
        </DialogDescription>
        <slot />
        <footer v-if="$slots.footer" class="o-dialog__footer"><slot name="footer" /></footer>
        <!-- Last in focus order, so initial focus lands on the dialog's own fields. -->
        <div class="o-dialog__close">
          <OIconButton :icon="X" :label="t('ds.dialog.close')" @click="open = false" />
        </div>
      </DialogContent>
    </DialogPortal>
  </DialogRoot>
</template>

<style>
/* Portalled content, so not scoped; the confirm dialog uses these classes too. */
.o-dialog__scrim {
  position: fixed;
  inset: 0;
  z-index: var(--o-layer-dialog);
  background: var(--o-color-scrim);
  animation: o-fade-in var(--o-duration-fast) linear;
}
.o-dialog {
  position: fixed;
  inset: 0;
  margin: auto;
  block-size: fit-content;
  max-block-size: calc(100% - var(--o-space-7));
  overflow: auto;
  z-index: var(--o-layer-dialog);
  display: flex;
  flex-direction: column;
  gap: var(--o-gap-stack);
  inline-size: min(calc(100% - var(--o-space-7)), calc(var(--o-space-9) * 8));
  padding: var(--o-space-6);
  border: 1px solid var(--o-color-border);
  border-radius: var(--o-radius-lg);
  background: var(--o-color-surface-raised);
  box-shadow: var(--o-shadow-dialog);
  animation: o-fade-in var(--o-duration-slow) var(--o-ease-standard);
}
.o-dialog__close {
  position: absolute;
  inset-block-start: var(--o-space-4);
  inset-inline-end: var(--o-space-4);
}
.o-dialog__title {
  margin: 0;
  padding-inline-end: var(--o-space-7);
  font-size: var(--o-text-lg);
  line-height: var(--o-text-lg-lh);
  font-weight: var(--o-weight-semibold);
}
.o-dialog__description {
  margin: 0;
  color: var(--o-color-text-muted);
}
.o-dialog__footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--o-space-3);
}
</style>

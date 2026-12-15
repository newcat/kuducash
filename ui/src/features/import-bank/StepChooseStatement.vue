<script setup lang="ts">
import { ref, useId } from 'vue'
import { useI18n } from 'vue-i18n'
import KButton from '@/design-system/components/KButton.vue'
import KInlineMessage from '@/design-system/components/KInlineMessage.vue'
import { usePlatform } from '@/platform/platform'

/**
 * Choose file (FEAT-IMPORT-BANK 2.1): desktop opens the native dialog; web mode uploads
 * the file from a field that also takes a dropped file (ADR 0012).
 */
defineProps<{
  /** A file is being registered. */
  busy: boolean
  /** Why the last file couldn't be used, shown until the next choice. */
  problem?: string | null
}>()
const emit = defineEmits<{ choose: []; file: [file: File] }>()
const { t } = useI18n()
const desktop = usePlatform().mode === 'desktop'
const inputId = useId()

function onFile(e: Event): void {
  const input = e.target as HTMLInputElement
  const file = input.files?.[0]
  // The same file can be chosen again after a problem.
  input.value = ''
  if (file) emit('file', file)
}

const dragging = ref(false)
function onDrop(e: DragEvent): void {
  dragging.value = false
  const file = e.dataTransfer?.files[0]
  if (file) emit('file', file)
}
</script>

<template>
  <div class="choose">
    <p class="choose__text">{{ t('import_bank.choose.text') }}</p>
    <div aria-live="polite">
      <KInlineMessage v-if="problem" tone="danger">{{ problem }}</KInlineMessage>
    </div>
    <div
      v-if="!desktop"
      class="choose__drop"
      :class="{ 'choose__drop--over': dragging }"
      @dragover.prevent="dragging = true"
      @dragleave="dragging = false"
      @drop.prevent="onDrop"
    >
      <label :for="inputId" class="choose__label">{{ t('import_bank.choose.field') }}</label>
      <input
        :id="inputId"
        class="choose__input"
        type="file"
        accept=".ofx,.qfx,.xml,.camt,.csv"
        :disabled="busy"
        @change="onFile"
      />
      <p class="choose__hint">{{ t('import_bank.choose.drop_hint') }}</p>
    </div>
    <div v-if="desktop" class="choose__actions">
      <KButton variant="primary" :pending="busy" @click="emit('choose')">{{
        t('import_bank.choose.button')
      }}</KButton>
    </div>
  </div>
</template>

<style scoped>
.choose {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-4);
}
.choose__text,
.choose__hint {
  margin: 0;
}
.choose__hint {
  font-size: var(--k-text-sm);
  color: var(--k-color-text-muted);
}
.choose__drop {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-2);
  padding: var(--k-space-5);
  border: 1px dashed var(--k-color-border);
  border-radius: var(--k-radius-md);
}
.choose__drop--over {
  border-color: var(--k-color-accent);
  background: var(--k-color-surface-selected);
}
.choose__label {
  font-weight: var(--k-weight-semibold);
}
.choose__input:focus-visible {
  outline: var(--k-focus-ring);
  outline-offset: var(--k-focus-ring-offset);
}
.choose__actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--k-space-3);
}
</style>

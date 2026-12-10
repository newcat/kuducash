<script setup lang="ts">
import { ref, useId } from 'vue'
import { useI18n } from 'vue-i18n'
import OButton from '@/design-system/components/OButton.vue'
import OInlineMessage from '@/design-system/components/OInlineMessage.vue'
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
      <OInlineMessage v-if="problem" tone="danger">{{ problem }}</OInlineMessage>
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
      <OButton variant="primary" :pending="busy" @click="emit('choose')">{{
        t('import_bank.choose.button')
      }}</OButton>
    </div>
  </div>
</template>

<style scoped>
.choose {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-4);
}
.choose__text,
.choose__hint {
  margin: 0;
}
.choose__hint {
  font-size: var(--o-text-sm);
  color: var(--o-color-text-muted);
}
.choose__drop {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-2);
  padding: var(--o-space-5);
  border: 1px dashed var(--o-color-border);
  border-radius: var(--o-radius-md);
}
.choose__drop--over {
  border-color: var(--o-color-accent);
  background: var(--o-color-surface-selected);
}
.choose__label {
  font-weight: var(--o-weight-semibold);
}
.choose__input:focus-visible {
  outline: var(--o-focus-ring);
  outline-offset: var(--o-focus-ring-offset);
}
.choose__actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--o-space-3);
}
</style>

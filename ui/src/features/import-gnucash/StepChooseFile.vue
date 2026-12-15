<script setup lang="ts">
import { ref, useId } from 'vue'
import { useI18n } from 'vue-i18n'
import { useClient } from '@/api'
import { KuduCashError } from '@/api/errors'
import type { ImportSourceDto } from '@/api/generated/types'
import { presentError } from '@/api/present'
import KButton from '@/design-system/components/KButton.vue'
import KInlineMessage from '@/design-system/components/KInlineMessage.vue'
import { usePlatform } from '@/platform/platform'

/**
 * Step 1 (FEAT-IMPORT-GNUCASH 2.2): desktop chooses a file with the native dialog; web
 * mode uploads it from a file field that also takes a dropped file.
 */
const props = defineProps<{
  /** Why the last file couldn't be used (a failed check), shown until the next choice. */
  problem?: string | null
}>()
const emit = defineEmits<{ chosen: [source: ImportSourceDto]; cancel: [] }>()
const i18n = useI18n()
const { t } = i18n
const client = useClient()
const platform = usePlatform()
const desktop = platform.mode === 'desktop'
const inputId = useId()

const pending = ref(false)
const problem = ref<string | null>(props.problem ?? null)

function message(e: unknown): string {
  return presentError(
    KuduCashError.from(e),
    (k, p) => t(k, p ?? {}),
    (k) => i18n.te(k),
  ).message
}

async function register(input: { path: string } | { file: File }): Promise<void> {
  problem.value = null
  pending.value = true
  try {
    emit('chosen', await client.createImportSource(input))
  } catch (e) {
    problem.value = message(e)
  } finally {
    pending.value = false
  }
}

async function choose(): Promise<void> {
  problem.value = null
  try {
    const path = await platform.chooseImportFile()
    if (path !== null) await register({ path })
  } catch (e) {
    problem.value = message(e)
  }
}

function onFile(e: Event): void {
  const input = e.target as HTMLInputElement
  const file = input.files?.[0]
  // The same file can be chosen again after a problem.
  input.value = ''
  if (file) void register({ file })
}

const dragging = ref(false)
function onDrop(e: DragEvent): void {
  dragging.value = false
  const file = e.dataTransfer?.files[0]
  if (file) void register({ file })
}
</script>

<template>
  <div class="choose">
    <p class="choose__text">{{ t('import.choose.text') }}</p>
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
      <label :for="inputId" class="choose__label">{{ t('import.choose.field') }}</label>
      <input
        :id="inputId"
        class="choose__input"
        type="file"
        accept=".gnucash,.xml,.gz,.sqlite,.sqlite3"
        :disabled="pending"
        @change="onFile"
      />
      <p class="choose__hint">{{ t('import.choose.drop_hint') }}</p>
    </div>
    <div class="choose__actions">
      <KButton v-if="desktop" variant="primary" :pending="pending" @click="choose">{{
        t('import.choose.button')
      }}</KButton>
      <KButton variant="ghost" :disabled="pending" @click="emit('cancel')">{{
        t('setup.cancel')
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

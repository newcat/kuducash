<script setup lang="ts">
import { computed, inject } from 'vue'
import { fieldKey } from './field'

const { type = 'text', multiline } = defineProps<{
  type?: 'text' | 'search'
  placeholder?: string
  /** A `<textarea>` that grows from 1 to 6 lines (UX-DESIGN-SYSTEM 11, AC20). */
  multiline?: boolean
}>()
const model = defineModel<string>({ required: true })
const field = inject(fieldKey, null)

const MAX_ROWS = 6
const rows = computed(() => Math.min(Math.max(model.value.split('\n').length, 1), MAX_ROWS))

/**
 * Shift+Enter inserts a line break and stops here, so the surrounding row doesn't save.
 * Enter travels on unhandled, as in a single-line field (a row may skip keys already
 * handled), and only the line break it would insert is cancelled. A composing Enter is
 * left alone: it confirms the composition.
 */
let breakAllowed = false
function onKeydown(e: KeyboardEvent) {
  if (e.key !== 'Enter' || e.isComposing) return
  breakAllowed = e.shiftKey
  if (e.shiftKey) e.stopPropagation()
}
function onBeforeinput(e: InputEvent) {
  const lineBreak = e.inputType === 'insertLineBreak' || e.inputType === 'insertParagraph'
  if (lineBreak && !breakAllowed) e.preventDefault()
  breakAllowed = false
}
</script>

<template>
  <textarea
    v-if="multiline"
    :id="field?.id"
    v-model="model"
    class="o-text-input o-text-input--multiline"
    :rows="rows"
    :placeholder="placeholder"
    :aria-describedby="field?.describedBy.value"
    :aria-invalid="field?.invalid.value ? 'true' : undefined"
    @keydown="onKeydown"
    @beforeinput="onBeforeinput"
  />
  <input
    v-else
    :id="field?.id"
    v-model="model"
    class="o-text-input"
    :type="type"
    :placeholder="placeholder"
    :aria-describedby="field?.describedBy.value"
    :aria-invalid="field?.invalid.value ? 'true' : undefined"
  />
</template>

<style scoped>
.o-text-input {
  box-sizing: border-box;
  block-size: var(--o-control-height);
  padding-inline: var(--o-control-padding-x);
  border: 1px solid var(--o-color-border-strong);
  border-radius: var(--o-radius-md);
  background: var(--o-color-surface);
  color: var(--o-color-text);
  font: inherit;
  font-size: var(--o-text-body);
}
.o-text-input--multiline {
  /* One line is exactly a control's height; more lines grow from there. */
  block-size: auto;
  min-block-size: var(--o-control-height);
  padding-block: calc((var(--o-control-height) - 1lh) / 2 - 1px);
  resize: none;
  overflow-y: auto;
}
.o-text-input::placeholder {
  color: var(--o-color-text-subtle);
}
.o-text-input[aria-invalid='true'] {
  border-color: var(--o-color-danger);
}
</style>

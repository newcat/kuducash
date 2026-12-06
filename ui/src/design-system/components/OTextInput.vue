<script setup lang="ts">
import { inject } from 'vue'
import { fieldKey } from './field'

const { type = 'text' } = defineProps<{ type?: 'text' | 'search'; placeholder?: string }>()
const model = defineModel<string>({ required: true })
const field = inject(fieldKey, null)
</script>

<template>
  <input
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
.o-text-input::placeholder {
  color: var(--o-color-text-subtle);
}
.o-text-input[aria-invalid='true'] {
  border-color: var(--o-color-danger);
}
</style>

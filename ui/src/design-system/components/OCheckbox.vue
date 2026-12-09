<script setup lang="ts">
import { Check, Minus } from '@lucide/vue'
import { CheckboxIndicator, CheckboxRoot } from 'reka-ui'
import { useId } from 'vue'
import OIcon from './OIcon.vue'

defineProps<{
  label: string
  disabled?: boolean
  /** The label stays the accessible name but isn't shown (e.g. a table's tick column). */
  labelHidden?: boolean
}>()
const model = defineModel<boolean | 'indeterminate'>({ required: true })
const id = useId()
</script>

<template>
  <div class="o-checkbox">
    <CheckboxRoot :id="id" v-model="model" class="o-checkbox__box" :disabled="disabled">
      <CheckboxIndicator>
        <OIcon :icon="model === 'indeterminate' ? Minus : Check" />
      </CheckboxIndicator>
    </CheckboxRoot>
    <label :for="id" :class="{ 'o-visually-hidden': labelHidden }">{{ label }}</label>
  </div>
</template>

<style scoped>
.o-checkbox {
  display: inline-flex;
  align-items: center;
  gap: var(--o-space-3);
}
.o-checkbox__box {
  display: grid;
  place-items: center;
  inline-size: var(--o-icon-md);
  block-size: var(--o-icon-md);
  padding: 0;
  border: 1px solid var(--o-color-border-strong);
  border-radius: var(--o-radius-sm);
  background: var(--o-color-surface);
  color: var(--o-color-on-accent);
}
.o-checkbox__box:disabled {
  border-color: var(--o-color-border-subtle);
  cursor: not-allowed;
}
.o-checkbox__box[data-state='checked'],
.o-checkbox__box[data-state='indeterminate'] {
  border-color: var(--o-color-accent);
  background: var(--o-color-accent);
}
</style>

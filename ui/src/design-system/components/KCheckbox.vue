<script setup lang="ts">
import { Check, Minus } from '@lucide/vue'
import { CheckboxIndicator, CheckboxRoot } from 'reka-ui'
import { useId } from 'vue'
import KIcon from './KIcon.vue'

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
  <div class="k-checkbox">
    <CheckboxRoot :id="id" v-model="model" class="k-checkbox__box" :disabled="disabled">
      <CheckboxIndicator>
        <KIcon :icon="model === 'indeterminate' ? Minus : Check" />
      </CheckboxIndicator>
    </CheckboxRoot>
    <label :for="id" :class="{ 'k-visually-hidden': labelHidden }">{{ label }}</label>
  </div>
</template>

<style scoped>
.k-checkbox {
  display: inline-flex;
  align-items: center;
  gap: var(--k-space-3);
}
.k-checkbox__box {
  display: grid;
  place-items: center;
  inline-size: var(--k-icon-md);
  block-size: var(--k-icon-md);
  padding: 0;
  border: 1px solid var(--k-color-border-strong);
  border-radius: var(--k-radius-sm);
  background: var(--k-color-surface);
  color: var(--k-color-on-accent);
}
.k-checkbox__box:disabled {
  border-color: var(--k-color-border-subtle);
  cursor: not-allowed;
}
.k-checkbox__box[data-state='checked'],
.k-checkbox__box[data-state='indeterminate'] {
  border-color: var(--k-color-accent);
  background: var(--k-color-accent);
}
</style>

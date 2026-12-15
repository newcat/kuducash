<script setup lang="ts" generic="T extends string">
import { RadioGroupIndicator, RadioGroupItem, RadioGroupRoot } from 'reka-ui'
import { useId } from 'vue'

defineProps<{
  options: readonly { value: T; label: string; description?: string }[]
  label: string
}>()
const model = defineModel<T>({ required: true })
const id = useId()
</script>

<template>
  <RadioGroupRoot v-model="model" class="k-radio-group" :aria-label="label">
    <div v-for="o in options" :key="o.value" class="k-radio-group__option">
      <RadioGroupItem
        :id="`${id}-${o.value}`"
        :value="o.value"
        class="k-radio-group__radio"
        :aria-describedby="o.description ? `${id}-${o.value}-d` : undefined"
      >
        <RadioGroupIndicator class="k-radio-group__dot" />
      </RadioGroupItem>
      <div>
        <label :for="`${id}-${o.value}`">{{ o.label }}</label>
        <p v-if="o.description" :id="`${id}-${o.value}-d`" class="k-radio-group__description">
          {{ o.description }}
        </p>
      </div>
    </div>
  </RadioGroupRoot>
</template>

<style scoped>
.k-radio-group {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-3);
}
.k-radio-group__option {
  display: flex;
  align-items: flex-start;
  gap: var(--k-space-3);
}
.k-radio-group__radio {
  display: grid;
  place-items: center;
  flex: none;
  inline-size: var(--k-icon-md);
  block-size: var(--k-icon-md);
  padding: 0;
  border: 1px solid var(--k-color-border-strong);
  border-radius: var(--k-radius-full);
  background: var(--k-color-surface);
}
.k-radio-group__dot {
  inline-size: var(--k-space-3);
  block-size: var(--k-space-3);
  border-radius: var(--k-radius-full);
  background: var(--k-color-accent);
}
.k-radio-group__description {
  margin: 0;
  color: var(--k-color-text-muted);
  font-size: var(--k-text-sm);
}
/* Forced colours drop backgrounds: the dot is painted in a system colour (UX-DESIGN-SYSTEM-AC15). */
@media (forced-colors: active) {
  .k-radio-group__dot {
    forced-color-adjust: none;
    background: Highlight;
  }
}
</style>

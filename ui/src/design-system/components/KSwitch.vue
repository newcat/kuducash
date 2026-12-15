<script setup lang="ts">
import { SwitchRoot, SwitchThumb } from 'reka-ui'
import { useId } from 'vue'

defineProps<{ label: string; description?: string; disabled?: boolean }>()
const model = defineModel<boolean>({ required: true })
const id = useId()
</script>

<template>
  <div class="k-switch">
    <div>
      <label :for="id">{{ label }}</label>
      <p v-if="description" :id="`${id}-d`" class="k-switch__description">{{ description }}</p>
    </div>
    <SwitchRoot
      :id="id"
      v-model="model"
      class="k-switch__track"
      :disabled="disabled"
      :aria-describedby="description ? `${id}-d` : undefined"
    >
      <SwitchThumb class="k-switch__thumb" />
    </SwitchRoot>
  </div>
</template>

<style scoped>
.k-switch__track:disabled {
  background: var(--k-color-border-subtle);
  cursor: not-allowed;
}
.k-switch {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--k-space-5);
}
.k-switch__description {
  margin: 0;
  color: var(--k-color-text-muted);
  font-size: var(--k-text-sm);
}
.k-switch__track {
  position: relative;
  flex: none;
  inline-size: calc(var(--k-icon-md) * 2);
  block-size: var(--k-icon-md);
  padding: 0;
  border: 1px solid var(--k-color-border-strong);
  border-radius: var(--k-radius-full);
  background: var(--k-color-surface-sunken);
}
.k-switch__track[data-state='checked'] {
  border-color: var(--k-color-accent);
  background: var(--k-color-accent);
}
.k-switch__thumb {
  display: block;
  inline-size: calc(var(--k-icon-md) - var(--k-space-2));
  block-size: calc(var(--k-icon-md) - var(--k-space-2));
  border-radius: var(--k-radius-full);
  background: var(--k-color-surface);
  transform: translateX(var(--k-space-1));
  transition: transform var(--k-duration-fast) var(--k-ease-standard);
}
.k-switch__thumb[data-state='checked'] {
  transform: translateX(calc(var(--k-icon-md) - var(--k-space-1)));
}
@media (prefers-reduced-motion: reduce) {
  .k-switch__thumb {
    transition: none;
  }
}
@media (forced-colors: active) {
  .k-switch__thumb {
    border: 1px solid ButtonText;
  }
}
</style>

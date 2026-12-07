<script setup lang="ts">
import { SwitchRoot, SwitchThumb } from 'reka-ui'
import { useId } from 'vue'

defineProps<{ label: string; description?: string; disabled?: boolean }>()
const model = defineModel<boolean>({ required: true })
const id = useId()
</script>

<template>
  <div class="o-switch">
    <div>
      <label :for="id">{{ label }}</label>
      <p v-if="description" :id="`${id}-d`" class="o-switch__description">{{ description }}</p>
    </div>
    <SwitchRoot
      :id="id"
      v-model="model"
      class="o-switch__track"
      :disabled="disabled"
      :aria-describedby="description ? `${id}-d` : undefined"
    >
      <SwitchThumb class="o-switch__thumb" />
    </SwitchRoot>
  </div>
</template>

<style scoped>
.o-switch__track:disabled {
  background: var(--o-color-border-subtle);
  cursor: not-allowed;
}
.o-switch {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--o-space-5);
}
.o-switch__description {
  margin: 0;
  color: var(--o-color-text-muted);
  font-size: var(--o-text-sm);
}
.o-switch__track {
  position: relative;
  flex: none;
  inline-size: calc(var(--o-icon-md) * 2);
  block-size: var(--o-icon-md);
  padding: 0;
  border: 1px solid var(--o-color-border-strong);
  border-radius: var(--o-radius-full);
  background: var(--o-color-surface-sunken);
}
.o-switch__track[data-state='checked'] {
  border-color: var(--o-color-accent);
  background: var(--o-color-accent);
}
.o-switch__thumb {
  display: block;
  inline-size: calc(var(--o-icon-md) - var(--o-space-2));
  block-size: calc(var(--o-icon-md) - var(--o-space-2));
  border-radius: var(--o-radius-full);
  background: var(--o-color-surface);
  transform: translateX(var(--o-space-1));
  transition: transform var(--o-duration-fast) var(--o-ease-standard);
}
.o-switch__thumb[data-state='checked'] {
  transform: translateX(calc(var(--o-icon-md) - var(--o-space-1)));
}
@media (prefers-reduced-motion: reduce) {
  .o-switch__thumb {
    transition: none;
  }
}
@media (forced-colors: active) {
  .o-switch__thumb {
    border: 1px solid ButtonText;
  }
}
</style>

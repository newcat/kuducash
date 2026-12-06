<script setup lang="ts">
import type { Component } from 'vue'
import OIcon from './OIcon.vue'
import OTooltip from './OTooltip.vue'

// Attributes and listeners belong on the button, not on the tooltip's provider.
defineOptions({ inheritAttrs: false })

defineProps<{
  /** The accessible name and the tooltip text; required for every icon-only control. */
  label: string
  icon: Component
  shortcut?: string
}>()
</script>

<template>
  <OTooltip :text="label" v-bind="shortcut ? { shortcut } : {}">
    <button v-bind="$attrs" type="button" class="o-icon-button" :aria-label="label">
      <OIcon :icon="icon" size="md" />
    </button>
  </OTooltip>
</template>

<style scoped>
.o-icon-button {
  display: inline-grid;
  place-items: center;
  inline-size: var(--o-control-height);
  block-size: var(--o-control-height);
  padding: 0;
  border: 1px solid transparent;
  border-radius: var(--o-radius-md);
  background: transparent;
  color: var(--o-color-text-muted);
  cursor: pointer;
}
.o-icon-button:hover {
  background: var(--o-color-surface-hover);
  color: var(--o-color-text);
}
@media (forced-colors: active) {
  .o-icon-button {
    border-color: ButtonText;
  }
}
</style>

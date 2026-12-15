<script setup lang="ts">
import type { Component } from 'vue'
import KIcon from './KIcon.vue'
import KTooltip from './KTooltip.vue'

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
  <KTooltip :text="label" v-bind="shortcut ? { shortcut } : {}">
    <button v-bind="$attrs" type="button" class="k-icon-button" :aria-label="label">
      <KIcon :icon="icon" size="md" />
    </button>
  </KTooltip>
</template>

<style scoped>
.k-icon-button {
  display: inline-grid;
  place-items: center;
  inline-size: var(--k-control-height);
  block-size: var(--k-control-height);
  padding: 0;
  border: 1px solid transparent;
  border-radius: var(--k-radius-md);
  background: transparent;
  color: var(--k-color-text-muted);
  cursor: pointer;
}
.k-icon-button:hover {
  background: var(--k-color-surface-hover);
  color: var(--k-color-text);
}
@media (forced-colors: active) {
  .k-icon-button {
    border-color: ButtonText;
  }
}
</style>

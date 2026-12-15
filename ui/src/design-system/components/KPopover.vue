<script setup lang="ts">
import { PopoverContent, PopoverPortal, PopoverRoot, PopoverTrigger } from 'reka-ui'

defineProps<{ label: string }>()
/** Open state, for callers that open it by other means (hover); it works uncontrolled too. */
const open = defineModel<boolean>('open', { default: false })
</script>

<template>
  <PopoverRoot v-model:open="open">
    <PopoverTrigger as-child><slot name="trigger" /></PopoverTrigger>
    <PopoverPortal>
      <PopoverContent class="k-popover" :aria-label="label" :side-offset="4">
        <slot />
      </PopoverContent>
    </PopoverPortal>
  </PopoverRoot>
</template>

<style>
.k-popover {
  z-index: var(--k-layer-popover);
  max-inline-size: var(--k-measure);
  padding: var(--k-space-4);
  border: 1px solid var(--k-color-border);
  border-radius: var(--k-radius-md);
  background: var(--k-color-surface-raised);
  box-shadow: var(--k-shadow-popover);
  animation: k-overlay-in var(--k-duration-base) var(--k-ease-standard);
}
@media (prefers-reduced-motion: reduce) {
  .k-popover {
    animation: k-fade-in var(--k-duration-fast) linear;
  }
}
</style>

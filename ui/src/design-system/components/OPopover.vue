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
      <PopoverContent class="o-popover" :aria-label="label" :side-offset="4">
        <slot />
      </PopoverContent>
    </PopoverPortal>
  </PopoverRoot>
</template>

<style>
.o-popover {
  z-index: var(--o-layer-popover);
  max-inline-size: var(--o-measure);
  padding: var(--o-space-4);
  border: 1px solid var(--o-color-border);
  border-radius: var(--o-radius-md);
  background: var(--o-color-surface-raised);
  box-shadow: var(--o-shadow-popover);
  animation: o-overlay-in var(--o-duration-base) var(--o-ease-standard);
}
@media (prefers-reduced-motion: reduce) {
  .o-popover {
    animation: o-fade-in var(--o-duration-fast) linear;
  }
}
</style>

<script setup lang="ts">
import {
  TooltipContent,
  TooltipPortal,
  TooltipProvider,
  TooltipRoot,
  TooltipTrigger,
} from 'reka-ui'
import OKbd from './OKbd.vue'

defineProps<{ text: string; shortcut?: string }>()
</script>

<template>
  <!-- Hover opens after 500 ms; keyboard focus opens at once (Reka's focus handling). -->
  <TooltipProvider :delay-duration="500" disable-hoverable-content>
    <TooltipRoot>
      <TooltipTrigger as-child>
        <slot />
      </TooltipTrigger>
      <TooltipPortal>
        <TooltipContent class="o-tooltip" side="bottom" :side-offset="4">
          <span>{{ text }}</span>
          <OKbd v-if="shortcut" :shortcut="shortcut" />
        </TooltipContent>
      </TooltipPortal>
    </TooltipRoot>
  </TooltipProvider>
</template>

<style>
/* Portalled content, so not scoped: Reka puts the class on an inner element that
   doesn't carry the scope attribute. */
.o-tooltip {
  display: flex;
  align-items: center;
  gap: var(--o-space-3);
  z-index: var(--o-layer-tooltip);
  padding: var(--o-space-2) var(--o-space-3);
  border: 1px solid var(--o-color-border);
  border-radius: var(--o-radius-md);
  background: var(--o-color-surface-raised);
  color: var(--o-color-text);
  box-shadow: var(--o-shadow-popover);
  font-size: var(--o-text-xs);
  line-height: var(--o-text-xs-lh);
}
</style>

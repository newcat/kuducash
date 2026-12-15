<script setup lang="ts">
import {
  TooltipContent,
  TooltipPortal,
  TooltipProvider,
  TooltipRoot,
  TooltipTrigger,
} from 'reka-ui'
import KKbd from './KKbd.vue'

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
        <TooltipContent class="k-tooltip" side="bottom" :side-offset="4">
          <span>{{ text }}</span>
          <KKbd v-if="shortcut" :shortcut="shortcut" />
        </TooltipContent>
      </TooltipPortal>
    </TooltipRoot>
  </TooltipProvider>
</template>

<style>
/* Portalled content, so not scoped: Reka puts the class on an inner element that
   doesn't carry the scope attribute. */
.k-tooltip {
  display: flex;
  align-items: center;
  gap: var(--k-space-3);
  z-index: var(--k-layer-tooltip);
  padding: var(--k-space-2) var(--k-space-3);
  border: 1px solid var(--k-color-border);
  border-radius: var(--k-radius-md);
  background: var(--k-color-surface-raised);
  color: var(--k-color-text);
  box-shadow: var(--k-shadow-popover);
  font-size: var(--k-text-xs);
  line-height: var(--k-text-xs-lh);
}
</style>

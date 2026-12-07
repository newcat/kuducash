<script setup lang="ts">
import {
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuItemIndicator,
  DropdownMenuItem,
  DropdownMenuPortal,
  DropdownMenuRoot,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from 'reka-ui'
import { isSeparator, type MenuItem } from './menu'
import { Check } from '@lucide/vue'
import OButton from './OButton.vue'
import OIcon from './OIcon.vue'
import OKbd from './OKbd.vue'

defineProps<{ items: readonly MenuItem[]; label: string }>()
/** Bound only when the owner opens the menu itself (e.g. from a shortcut). */
const open = defineModel<boolean>('open')
</script>

<template>
  <DropdownMenuRoot v-bind="open === undefined ? {} : { open }" @update:open="open = $event">
    <DropdownMenuTrigger as-child>
      <slot name="trigger"
        ><OButton variant="ghost">{{ label }}</OButton></slot
      >
    </DropdownMenuTrigger>
    <DropdownMenuPortal>
      <DropdownMenuContent class="o-menu" :side-offset="4" align="start">
        <template
          v-for="(item, i) in items"
          :key="isSeparator(item) ? `sep-${String(i)}` : item.id"
        >
          <DropdownMenuSeparator v-if="isSeparator(item)" class="o-menu__separator" />
          <DropdownMenuCheckboxItem
            v-else-if="item.checked !== undefined"
            :data-item-id="item.id"
            class="o-menu__item"
            :model-value="item.checked"
            :disabled="item.disabled ?? false"
            @select="item.run()"
          >
            <span>{{ item.label }}</span>
            <DropdownMenuItemIndicator class="o-menu__check"
              ><OIcon :icon="Check"
            /></DropdownMenuItemIndicator>
          </DropdownMenuCheckboxItem>
          <DropdownMenuItem
            v-else
            :data-item-id="item.id"
            class="o-menu__item"
            :class="{ 'o-menu__item--danger': item.danger }"
            :disabled="item.disabled ?? false"
            @select="item.run()"
          >
            <span>{{ item.label }}</span>
            <OKbd v-if="item.shortcut" :shortcut="item.shortcut" />
          </DropdownMenuItem>
        </template>
      </DropdownMenuContent>
    </DropdownMenuPortal>
  </DropdownMenuRoot>
</template>

<style>
/* Shared by OMenu and OContextMenu; their content is portalled, so not scoped. */
.o-menu {
  z-index: var(--o-layer-popover);
  min-inline-size: calc(var(--o-space-9) * 3);
  padding: var(--o-space-2);
  border: 1px solid var(--o-color-border);
  border-radius: var(--o-radius-md);
  background: var(--o-color-surface-raised);
  box-shadow: var(--o-shadow-popover);
  animation: o-overlay-in var(--o-duration-base) var(--o-ease-standard);
}
.o-menu__item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--o-space-5);
  block-size: var(--o-control-height);
  padding-inline: var(--o-control-padding-x);
  border-radius: var(--o-radius-sm);
  color: var(--o-color-text);
  cursor: pointer;
  outline: none;
}
.o-menu__item[data-highlighted] {
  background: var(--o-color-surface-hover);
}
.o-menu__item[data-disabled] {
  color: var(--o-color-text-subtle);
  cursor: default;
}
.o-menu__item--danger {
  color: var(--o-color-danger);
}
.o-menu__separator {
  block-size: 1px;
  margin-block: var(--o-space-2);
  background: var(--o-color-border-subtle);
}
@keyframes o-overlay-in {
  from {
    opacity: 0;
    transform: translateY(calc(var(--o-space-2) * -1));
  }
}
@media (prefers-reduced-motion: reduce) {
  .o-menu {
    animation: o-fade-in var(--o-duration-fast) linear;
  }
}
@keyframes o-fade-in {
  from {
    opacity: 0;
  }
}
</style>

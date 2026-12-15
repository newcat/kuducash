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
import KButton from './KButton.vue'
import KIcon from './KIcon.vue'
import KKbd from './KKbd.vue'

defineProps<{ items: readonly MenuItem[]; label: string }>()
/** Bound only when the owner opens the menu itself (e.g. from a shortcut). */
const open = defineModel<boolean>('open')
</script>

<template>
  <DropdownMenuRoot v-bind="open === undefined ? {} : { open }" @update:open="open = $event">
    <DropdownMenuTrigger as-child>
      <slot name="trigger"
        ><KButton variant="ghost">{{ label }}</KButton></slot
      >
    </DropdownMenuTrigger>
    <DropdownMenuPortal>
      <DropdownMenuContent class="k-menu" :side-offset="4" align="start">
        <template
          v-for="(item, i) in items"
          :key="isSeparator(item) ? `sep-${String(i)}` : item.id"
        >
          <DropdownMenuSeparator v-if="isSeparator(item)" class="k-menu__separator" />
          <DropdownMenuCheckboxItem
            v-else-if="item.checked !== undefined"
            :data-item-id="item.id"
            class="k-menu__item"
            :model-value="item.checked"
            :disabled="item.disabled ?? false"
            @select="item.run()"
          >
            <span>{{ item.label }}</span>
            <DropdownMenuItemIndicator class="k-menu__check"
              ><KIcon :icon="Check"
            /></DropdownMenuItemIndicator>
          </DropdownMenuCheckboxItem>
          <DropdownMenuItem
            v-else
            :data-item-id="item.id"
            class="k-menu__item"
            :class="{ 'k-menu__item--danger': item.danger }"
            :disabled="item.disabled ?? false"
            @select="item.run()"
          >
            <span>{{ item.label }}</span>
            <KKbd v-if="item.shortcut" :shortcut="item.shortcut" />
          </DropdownMenuItem>
        </template>
      </DropdownMenuContent>
    </DropdownMenuPortal>
  </DropdownMenuRoot>
</template>

<style>
/* Shared by KMenu and KContextMenu; their content is portalled, so not scoped. */
.k-menu {
  z-index: var(--k-layer-popover);
  min-inline-size: calc(var(--k-space-9) * 3);
  padding: var(--k-space-2);
  border: 1px solid var(--k-color-border);
  border-radius: var(--k-radius-md);
  background: var(--k-color-surface-raised);
  box-shadow: var(--k-shadow-popover);
  animation: k-overlay-in var(--k-duration-base) var(--k-ease-standard);
}
.k-menu__item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--k-space-5);
  block-size: var(--k-control-height);
  padding-inline: var(--k-control-padding-x);
  border-radius: var(--k-radius-sm);
  color: var(--k-color-text);
  cursor: pointer;
  outline: none;
}
.k-menu__item[data-disabled] {
  color: var(--k-color-text-subtle);
  cursor: default;
}
.k-menu__item--danger {
  color: var(--k-color-danger);
}
.k-menu__separator {
  block-size: 1px;
  margin-block: var(--k-space-2);
  background: var(--k-color-border-subtle);
}
@keyframes k-overlay-in {
  from {
    opacity: 0;
    transform: translateY(calc(var(--k-space-2) * -1));
  }
}
@media (prefers-reduced-motion: reduce) {
  .k-menu {
    animation: k-fade-in var(--k-duration-fast) linear;
  }
}
@keyframes k-fade-in {
  from {
    opacity: 0;
  }
}
</style>

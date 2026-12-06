<script setup lang="ts">
import {
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuPortal,
  ContextMenuRoot,
  ContextMenuSeparator,
  ContextMenuTrigger,
} from 'reka-ui'
import { isSeparator, type MenuItem } from './menu'
import OKbd from './OKbd.vue'

defineProps<{ items: readonly MenuItem[] }>()

/**
 * Shift+F10 and the Menu key open the menu at the focused element (§11). Reka listens
 * for `contextmenu`; the keys don't send one everywhere, so they are turned into one.
 */
function onKeydown(e: KeyboardEvent) {
  if (!((e.key === 'F10' && e.shiftKey) || e.key === 'ContextMenu')) return
  const target = e.target as HTMLElement
  e.preventDefault()
  const r = target.getBoundingClientRect()
  target.dispatchEvent(
    new MouseEvent('contextmenu', {
      bubbles: true,
      cancelable: true,
      clientX: r.left,
      clientY: r.bottom,
    }),
  )
}
</script>

<template>
  <ContextMenuRoot>
    <ContextMenuTrigger as-child>
      <div class="o-context-menu" @keydown="onKeydown"><slot /></div>
    </ContextMenuTrigger>
    <ContextMenuPortal>
      <ContextMenuContent class="o-menu">
        <template
          v-for="(item, i) in items"
          :key="isSeparator(item) ? `sep-${String(i)}` : item.id"
        >
          <ContextMenuSeparator v-if="isSeparator(item)" class="o-menu__separator" />
          <ContextMenuItem
            v-else
            :data-item-id="item.id"
            class="o-menu__item"
            :class="{ 'o-menu__item--danger': item.danger }"
            :disabled="item.disabled ?? false"
            @select="item.run()"
          >
            <span>{{ item.label }}</span>
            <OKbd v-if="item.shortcut" :shortcut="item.shortcut" />
          </ContextMenuItem>
        </template>
      </ContextMenuContent>
    </ContextMenuPortal>
  </ContextMenuRoot>
</template>

<style scoped>
.o-context-menu {
  display: contents;
}
</style>

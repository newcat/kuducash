<script setup lang="ts">
import { useVirtualizer } from '@tanstack/vue-virtual'
import { computed, ref } from 'vue'

/**
 * A long list grouped by kind (FEAT-IMPORT-GNUCASH UX notes, AC30): the kinds with their
 * counts come first, visible without scrolling; the rows below are virtualised.
 */
export interface ItemGroup {
  kind: string
  label: string
  count: string
  /** The rows; empty for a counted kind shown as one line. */
  lines: readonly string[]
}

const props = defineProps<{ label: string; groups: readonly ItemGroup[] }>()

type Row = { key: string; heading: boolean; text: string }
const rows = computed<Row[]>(() =>
  props.groups.flatMap((g) => [
    { key: `h-${g.kind}`, heading: true, text: `${g.label} (${g.count})` },
    ...g.lines.map((text, i) => ({ key: `${g.kind}-${String(i)}`, heading: false, text })),
  ]),
)

const scroller = ref<HTMLElement | null>(null)
const virtualizer = useVirtualizer(
  computed(() => ({
    count: rows.value.length,
    getScrollElement: () => scroller.value,
    estimateSize: () => 36,
    overscan: 8,
  })),
)
// Rows that wrap are taller than the estimate; each is measured once rendered.
function measure(el: unknown): void {
  if (el instanceof Element) virtualizer.value.measureElement(el)
}
</script>

<template>
  <div class="items">
    <ul class="items__counts" :aria-label="label">
      <li v-for="g in groups" :key="g.kind">
        <span>{{ g.label }}</span> <span class="items__count">{{ g.count }}</span>
      </li>
    </ul>
    <div ref="scroller" class="items__scroller" tabindex="0" :aria-label="label" role="region">
      <ul class="items__rows" :style="{ blockSize: `${String(virtualizer.getTotalSize())}px` }">
        <li
          v-for="item in virtualizer.getVirtualItems()"
          :key="rows[item.index]?.key"
          :ref="(el) => measure(el)"
          :data-index="item.index"
          class="items__row"
          :class="{ 'items__row--heading': rows[item.index]?.heading }"
          :style="{ transform: `translateY(${String(item.start)}px)` }"
        >
          {{ rows[item.index]?.text }}
        </li>
      </ul>
    </div>
  </div>
</template>

<style scoped>
.items {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-3);
}
.items__counts {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-1);
  margin: 0;
  padding: 0;
  list-style: none;
}
.items__count {
  font-variant-numeric: tabular-nums;
  font-weight: var(--o-weight-semibold);
}
.items__scroller {
  max-block-size: calc(var(--o-row-height) * 12);
  overflow: auto;
  border: 1px solid var(--o-color-border-subtle);
  border-radius: var(--o-radius-md);
}
.items__scroller:focus-visible {
  outline: var(--o-focus-ring);
  outline-offset: var(--o-focus-ring-offset);
}
.items__rows {
  position: relative;
  margin: 0;
  padding: 0;
  list-style: none;
}
.items__row {
  position: absolute;
  inset-inline: 0;
  top: 0;
  padding: var(--o-space-2) var(--o-space-3);
  font-size: var(--o-text-sm);
  overflow-wrap: anywhere;
}
.items__row--heading {
  font-weight: var(--o-weight-semibold);
}
</style>

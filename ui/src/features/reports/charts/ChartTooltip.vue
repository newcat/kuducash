<script setup lang="ts">
import { TriangleAlert } from '@lucide/vue'
import { computed } from 'vue'
import KIcon from '@/design-system/components/KIcon.vue'
import type { LineTip } from './lineTypes'
import { layoutTip } from './tipLayout'

/**
 * The tooltip box of a bucket: a title, lines with their amounts in a column, a warning icon at the
 * end of each line with `marker`, and the notes that explain the icons.
 * It sits at `x` unless that would pass the chart's right edge, then it ends at `flipX`.
 */
const props = defineProps<{
  tip: LineTip
  x: number
  flipX: number
  y: number
  chartWidth: number
  testid: string
}>()

const ICON = 16
const layout = computed(() => layoutTip(props.tip))
const left = computed(() => {
  const { w } = layout.value
  return Math.max(props.x + w > props.chartWidth - 8 ? props.flipX - w : props.x, 4)
})
</script>

<template>
  <g class="k-tip" :data-testid="testid">
    <slot />
    <rect class="k-tip__box" :x="left" :y="y" :width="layout.w" :height="layout.h" rx="4" />
    <text :x="left + layout.textX" :y="y + layout.titleY" class="k-tip__title">
      {{ tip.title }}
    </text>
    <g v-for="(r, i) in layout.rows" :key="i">
      <text
        :x="left + layout.textX"
        :y="y + r.y"
        class="k-tip__line"
        :class="{ 'k-tip__line--name': r.amount !== null }"
      >
        {{ r.text }}
      </text>
      <text
        v-if="r.amount !== null"
        :x="left + layout.amountX"
        :y="y + r.y"
        text-anchor="end"
        class="k-tip__line"
      >
        {{ r.amount }}
      </text>
      <KIcon
        v-if="r.marker"
        :icon="TriangleAlert"
        class="k-chart__tip-icon"
        :x="left + layout.iconX"
        :y="y + r.y - 12.5"
        :width="ICON"
        :height="ICON"
      />
    </g>
    <text
      v-for="(n, i) in layout.notes"
      :key="`note-${String(i)}`"
      :x="left + layout.textX"
      :y="y + n.y"
      class="k-tip__note"
    >
      {{ n.text }}
    </text>
  </g>
</template>

<style scoped>
.k-tip__box {
  fill: var(--k-color-surface);
  stroke: var(--k-color-border);
  stroke-width: 1px;
}
.k-tip__title {
  fill: var(--k-color-text);
  font-size: var(--k-text-sm);
  font-weight: var(--k-weight-semibold);
}
.k-tip__line {
  fill: var(--k-color-text);
  font-size: var(--k-text-sm);
  font-variant-numeric: var(--k-font-numeric);
}
.k-tip__line--name,
.k-tip__note {
  fill: var(--k-color-text-muted);
}
.k-tip__note {
  font-size: var(--k-text-xs);
}
</style>

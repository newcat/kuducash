<script setup lang="ts">
import { TriangleAlert } from '@lucide/vue'
import { computed } from 'vue'
import KIcon from '@/design-system/components/KIcon.vue'
import type { LineTip } from './lineTypes'

/**
 * The tooltip box of a bucket: a title and lines, a line with `marker` led by the warning icon.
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

const box = computed(() => {
  const chars = Math.max(props.tip.title.length, ...props.tip.lines.map((l) => l.text.length + 3))
  const w = chars * 7 + 24
  const h = 20 + (props.tip.lines.length + 1) * 18
  const left = props.x + w > props.chartWidth - 8 ? props.flipX - w : props.x
  return { x: Math.max(left, 4), w, h }
})
</script>

<template>
  <g class="k-tip" :data-testid="testid">
    <slot />
    <rect class="k-tip__box" :x="box.x" :y="y" :width="box.w" :height="box.h" rx="4" />
    <text :x="box.x + 12" :y="y + 22" class="k-tip__title">{{ tip.title }}</text>
    <g v-for="(l, i) in tip.lines" :key="i">
      <KIcon
        v-if="l.marker"
        :icon="TriangleAlert"
        class="k-chart__tip-icon"
        :x="box.x + 12"
        :y="y + 22 + (i + 1) * 18 - 12"
      />
      <text :x="box.x + (l.marker ? 32 : 12)" :y="y + 22 + (i + 1) * 18" class="k-tip__line">
        {{ l.text }}
      </text>
    </g>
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
</style>

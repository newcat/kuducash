<script setup lang="ts">
import { TriangleAlert } from '@lucide/vue'
import { computed } from 'vue'
import type { BucketDto, BucketKindDto } from '@/api/generated/types'
import KIcon from '@/design-system/components/KIcon.vue'
import ChartGrid from './ChartGrid.vue'
import ChartTooltip from './ChartTooltip.vue'
import { linearScale } from './scale'
import { useBucketAxis, useShownBucket } from './useChart'
import type { LineSeries, LineTip } from './lineTypes'

/**
 * A line per series over the buckets (FEAT-REPORTS-BASIC 4.2), drawn inside a ChartFrame's slot.
 * It draws the known part of every value; a point whose value is incomplete gets the warning
 * icon above it, and a stale value is marked in the tooltip only (3.5). There is no click.
 */

const props = defineProps<{
  series: readonly LineSeries[]
  buckets: readonly BucketDto[]
  kind: BucketKindDto
  tips: readonly LineTip[]
  /** Formats an amount of the chart's currency (ticks and end labels). */
  format: (amount: string) => string
  /** From the frame's slot. */
  width: number
  height: number
  active: number
  focused: boolean
}>()
const MARGIN = { top: 28, bottom: 28, left: 72 }
const ICON = 16
const LABEL_GAP = 34
const right = computed(() => (props.width < 480 ? 96 : 160))
const plot = computed(() => ({
  w: Math.max(props.width - MARGIN.left - right.value, 1),
  h: Math.max(props.height - MARGIN.top - MARGIN.bottom, 1),
}))

const scale = computed(() =>
  linearScale(
    props.series.flatMap((s) => s.values.map((v) => v.known.amount)),
    plot.value.h,
  ),
)
const y = (amount: string): number => MARGIN.top + scale.value.y(amount)
const x = (i: number): number =>
  MARGIN.left +
  (props.buckets.length < 2 ? plot.value.w / 2 : (i * plot.value.w) / (props.buckets.length - 1))
const zeroY = computed(() => y('0'))

const paths = computed(() =>
  props.series.map((s) => ({
    s,
    d: s.values
      .map((v, i) => `${i === 0 ? 'M' : 'L'}${String(x(i))} ${String(y(v.known.amount))}`)
      .join(' '),
  })),
)

/** A point is incomplete when any series' value of the bucket is; the icon sits above the highest. */
const warnings = computed(() =>
  props.buckets.flatMap((b, i) => {
    const tops = props.series
      .filter((s) => s.values[i]?.status === 'missing')
      .map((s) => y(s.values[i]?.known.amount ?? '0'))
    return tops.length === 0 ? [] : [{ first: b.first, x: x(i), y: Math.min(...tops) }]
  }),
)

const axis = useBucketAxis(
  () => props.buckets,
  () => props.kind,
  computed(() => plot.value.w),
)

/** End labels at the last point, pushed apart so that none overlap. */
const ends = computed(() => {
  const last = props.buckets.length - 1
  const items = props.series
    .map((s) => ({ s, at: y(s.values[last]?.known.amount ?? '0'), amount: s.values[last] }))
    .filter((e) => e.amount !== undefined)
    .sort((a, b) => a.at - b.at)
  let floor = -Infinity
  return items.map((e) => {
    const top = Math.max(e.at, floor + LABEL_GAP)
    floor = top
    return { ...e, top, text: props.format(e.amount?.known.amount ?? '0') }
  })
})

const { hovered, shown } = useShownBucket(() => props)
const tip = computed(() => props.tips[shown.value] ?? null)
const column = computed(() =>
  props.buckets.length < 2 ? plot.value.w : plot.value.w / (props.buckets.length - 1),
)
</script>

<template>
  <g class="k-line">
    <ChartGrid
      :ticks="scale.ticks"
      :left="MARGIN.left"
      :right="MARGIN.left + plot.w"
      :y="y"
      :zero-y="zeroY"
      :format="format"
      :axis="axis.map((a) => ({ ...a, x: x(a.i) }))"
      :axis-y="height - 8"
    />

    <path
      v-for="p in paths"
      :key="p.s.name"
      class="k-chart__mark k-line__path"
      :d="p.d"
      :stroke="p.s.tone"
      :stroke-width="p.s.emphasis ? 2 : 1"
      fill="none"
    />
    <template v-for="p in paths" :key="p.s.name">
      <circle
        v-for="(v, i) in p.s.emphasis ? p.s.values : []"
        :key="i"
        class="k-chart__mark k-line__point"
        :cx="x(i)"
        :cy="y(v.known.amount)"
        r="3"
        :fill="p.s.tone"
      />
    </template>

    <KIcon
      v-for="w in warnings"
      :key="w.first"
      :icon="TriangleAlert"
      class="k-chart__warn"
      :width="ICON"
      :height="ICON"
      :data-first="w.first"
      :x="w.x - ICON / 2"
      :y="w.y - ICON - 6"
    />

    <g v-for="e in ends" :key="e.s.name" class="k-line__end">
      <text
        :x="MARGIN.left + plot.w + 10"
        :y="e.top"
        :fill="e.s.tone"
        class="k-line__name"
        dy="0.32em"
      >
        {{ e.s.name }}
      </text>
      <text :x="MARGIN.left + plot.w + 10" :y="e.top + 14" class="k-line__amount" dy="0.32em">
        {{ e.text }}
      </text>
    </g>

    <rect
      v-for="(b, i) in buckets"
      :key="b.first"
      class="k-line__hit"
      :x="x(i) - column / 2"
      :y="MARGIN.top"
      :width="column"
      :height="plot.h"
      @mouseenter="hovered = i"
      @mouseleave="hovered = -1"
    />

    <ChartTooltip
      v-if="tip !== null"
      :tip="tip"
      :x="x(shown) + 12"
      :flip-x="x(shown) - 12"
      :y="MARGIN.top"
      :chart-width="width"
      testid="line-tip"
    >
      <line
        class="k-line__guide"
        :x1="x(shown)"
        :x2="x(shown)"
        :y1="MARGIN.top"
        :y2="MARGIN.top + plot.h"
      />
      <circle
        v-if="focused"
        class="k-line__ring"
        :cx="x(shown)"
        :cy="y(series.find((s) => s.emphasis)?.values[shown]?.known.amount ?? '0')"
        r="7"
        fill="none"
        stroke-width="2"
      />
    </ChartTooltip>
  </g>
</template>

<style scoped>
.k-line__amount {
  fill: var(--k-color-text-muted);
  font-size: var(--k-text-sm);
  font-variant-numeric: var(--k-font-numeric);
}
.k-line__name {
  font-size: var(--k-text-sm);
  font-weight: var(--k-weight-semibold);
}
.k-line__path {
  stroke-linejoin: round;
  stroke-linecap: round;
}
.k-line__hit {
  fill: transparent;
}
.k-line__guide {
  stroke: var(--k-color-border);
  stroke-width: 1px;
}
.k-line__ring {
  stroke: var(--k-color-focus);
}
@media (forced-colors: active) {
  .k-line__path {
    stroke: CanvasText;
  }
}
</style>

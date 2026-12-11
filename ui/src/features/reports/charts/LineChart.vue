<script setup lang="ts">
import { TriangleAlert } from '@lucide/vue'
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import type { BucketDto, BucketKindDto } from '@/api/generated/types'
import OIcon from '@/design-system/components/OIcon.vue'
import { useFormat } from '@/i18n/context'
import { bucketLabel, thinLabels } from '../present'
import { linearScale } from './scale'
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
const { t } = useI18n()
const ctx = useFormat()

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

const step = computed(() => thinLabels(props.buckets.length, plot.value.w))
const axis = computed(() =>
  props.buckets.flatMap((b, i) =>
    i % step.value === 0
      ? [{ i, text: bucketLabel({ ...b, so_far: false }, props.kind, ctx.value, t) }]
      : [],
  ),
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

const hovered = ref(-1)
const shown = computed(() =>
  hovered.value >= 0 ? hovered.value : props.focused && props.active >= 0 ? props.active : -1,
)
const tip = computed(() => {
  const tipOf = props.tips[shown.value]
  if (tipOf === undefined) return null
  const chars = Math.max(tipOf.title.length, ...tipOf.lines.map((l) => l.text.length + 3))
  const w = chars * 7 + 24
  const h = 20 + (tipOf.lines.length + 1) * 18
  const px = x(shown.value)
  const left = px + w + 12 > props.width - 8 ? px - w - 12 : px + 12
  return { ...tipOf, x: Math.max(left, 4), y: MARGIN.top, w, h }
})
const column = computed(() =>
  props.buckets.length < 2 ? plot.value.w : plot.value.w / (props.buckets.length - 1),
)
</script>

<template>
  <g class="o-line">
    <g class="o-line__grid">
      <g v-for="tick in scale.ticks" :key="tick">
        <line
          :x1="MARGIN.left"
          :x2="MARGIN.left + plot.w"
          :y1="y(tick)"
          :y2="y(tick)"
          :class="{ 'o-line__zero': y(tick) === zeroY }"
        />
        <text :x="MARGIN.left - 8" :y="y(tick)" class="o-line__tick" text-anchor="end" dy="0.32em">
          {{ format(tick) }}
        </text>
      </g>
    </g>
    <text
      v-for="a in axis"
      :key="a.i"
      :x="x(a.i)"
      :y="height - 8"
      class="o-line__tick"
      text-anchor="middle"
    >
      {{ a.text }}
    </text>

    <path
      v-for="p in paths"
      :key="p.s.name"
      class="o-chart__mark o-line__path"
      :d="p.d"
      :stroke="p.s.tone"
      :stroke-width="p.s.emphasis ? 2 : 1"
      fill="none"
    />
    <template v-for="p in paths" :key="p.s.name">
      <circle
        v-for="(v, i) in p.s.emphasis ? p.s.values : []"
        :key="i"
        class="o-chart__mark o-line__point"
        :cx="x(i)"
        :cy="y(v.known.amount)"
        r="3"
        :fill="p.s.tone"
      />
    </template>

    <OIcon
      v-for="w in warnings"
      :key="w.first"
      :icon="TriangleAlert"
      class="o-line__warn"
      :data-first="w.first"
      :x="w.x - ICON / 2"
      :y="w.y - ICON - 6"
    />

    <g v-for="e in ends" :key="e.s.name" class="o-line__end">
      <text
        :x="MARGIN.left + plot.w + 10"
        :y="e.top"
        :fill="e.s.tone"
        class="o-line__name"
        dy="0.32em"
      >
        {{ e.s.name }}
      </text>
      <text :x="MARGIN.left + plot.w + 10" :y="e.top + 14" class="o-line__amount" dy="0.32em">
        {{ e.text }}
      </text>
    </g>

    <rect
      v-for="(b, i) in buckets"
      :key="b.first"
      class="o-line__hit"
      :x="x(i) - column / 2"
      :y="MARGIN.top"
      :width="column"
      :height="plot.h"
      @mouseenter="hovered = i"
      @mouseleave="hovered = -1"
    />

    <g v-if="tip !== null" class="o-line__tip" data-testid="line-tip">
      <line
        class="o-line__guide"
        :x1="x(shown)"
        :x2="x(shown)"
        :y1="MARGIN.top"
        :y2="MARGIN.top + plot.h"
      />
      <circle
        v-if="focused"
        class="o-line__ring"
        :cx="x(shown)"
        :cy="y(series.find((s) => s.emphasis)?.values[shown]?.known.amount ?? '0')"
        r="7"
        fill="none"
        stroke-width="2"
      />
      <rect class="o-line__tip-box" :x="tip.x" :y="tip.y" :width="tip.w" :height="tip.h" rx="4" />
      <text :x="tip.x + 12" :y="tip.y + 22" class="o-line__tip-title">{{ tip.title }}</text>
      <g v-for="(l, i) in tip.lines" :key="i">
        <OIcon
          v-if="l.marker"
          :icon="TriangleAlert"
          class="o-line__tip-icon"
          :x="tip.x + 12"
          :y="tip.y + 22 + (i + 1) * 18 - 12"
        />
        <text
          :x="tip.x + (l.marker ? 32 : 12)"
          :y="tip.y + 22 + (i + 1) * 18"
          class="o-line__tip-line"
        >
          {{ l.text }}
        </text>
      </g>
    </g>
  </g>
</template>

<style scoped>
.o-line__grid line {
  stroke: var(--o-color-border-subtle);
  stroke-width: 1px;
}
.o-line__grid .o-line__zero {
  stroke: var(--o-color-border);
}
.o-line__tick,
.o-line__amount {
  fill: var(--o-color-text-muted);
  font-size: var(--o-text-sm);
  font-variant-numeric: var(--o-font-numeric);
}
.o-line__name {
  font-size: var(--o-text-sm);
  font-weight: var(--o-weight-semibold);
}
.o-line__path {
  stroke-linejoin: round;
  stroke-linecap: round;
}
.o-line__warn,
.o-line__tip-icon {
  color: var(--o-color-warning);
  inline-size: var(--o-icon-sm);
  block-size: var(--o-icon-sm);
}
.o-line__hit {
  fill: transparent;
}
.o-line__guide {
  stroke: var(--o-color-border);
  stroke-width: 1px;
}
.o-line__ring {
  stroke: var(--o-color-focus);
}
.o-line__tip-box {
  fill: var(--o-color-surface);
  stroke: var(--o-color-border);
  stroke-width: 1px;
}
.o-line__tip-title {
  fill: var(--o-color-text);
  font-size: var(--o-text-sm);
  font-weight: var(--o-weight-semibold);
}
.o-line__tip-line {
  fill: var(--o-color-text);
  font-size: var(--o-text-sm);
  font-variant-numeric: var(--o-font-numeric);
}
@media (forced-colors: active) {
  .o-line__path {
    stroke: CanvasText;
  }
}
</style>

<script setup lang="ts">
import { TriangleAlert } from '@lucide/vue'
import Decimal from 'decimal.js'
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import type { BucketDto, BucketKindDto } from '@/api/generated/types'
import OIcon from '@/design-system/components/OIcon.vue'
import { useFormat } from '@/i18n/context'
import { bucketLabel, thinLabels } from '../present'
import type { ColumnSeries } from './columnTypes'
import { linearScale } from './scale'

/**
 * Columns per bucket, grouped side by side or stacked (FEAT-REPORTS-BASIC 5.2, 7.2), drawn inside
 * a ChartFrame's slot. A bar draws the known part of its value; an incomplete one gets the warning
 * icon above it, and a stale one is marked in the tooltip only (3.5). Stacked segments are
 * separated by a 2 px gap in the surface colour. Positions are pixels, not amounts (decision 13).
 */
const props = defineProps<{
  buckets: readonly BucketDto[]
  kind: BucketKindDto
  series: readonly ColumnSeries[]
  stacked: boolean
  /** The tooltip and screen-reader line of one bar. */
  itemText: (bucket: number, series: number) => string
  /** Whether a click or Enter on the bar opens something. */
  activatable: (bucket: number, series: number) => boolean
  /** The bar's value is incomplete: the icon shows above the bar. */
  incomplete: (bucket: number, series: number) => boolean
  /** The tooltip line carries a warning icon (incomplete or stale). */
  marked: (bucket: number, series: number) => boolean
  /** The tooltip's heading and an optional last line (e.g. "Saved €620.10"). */
  title: (bucket: number) => string
  footer: (bucket: number) => string
  format: (amount: string) => string
  /** From the frame's slot. */
  width: number
  height: number
  active: number
  focused: boolean
  patternId: (index: number) => string
}>()
const emit = defineEmits<{ activate: [bucket: number, series: number] }>()
const { t } = useI18n()
const ctx = useFormat()

const MARGIN = { top: 36, bottom: 28, left: 72, right: 16 }
const ICON = 16
const GAP = 2
const MAX_BAR = 40
const plot = computed(() => ({
  w: Math.max(props.width - MARGIN.left - MARGIN.right, 1),
  h: Math.max(props.height - MARGIN.top - MARGIN.bottom, 1),
}))

const colour = (s: { colour: number }) => `var(--o-color-chart-${String(s.colour)})`

/** Stacked: running totals per bucket, so segment `s` spans `from[b][s]` to `to[b][s]`. */
const spans = computed(() =>
  props.buckets.map((_, b) => {
    let run = new Decimal(0)
    return props.series.map((s) => {
      const v = new Decimal(s.values[b] ?? '0')
      if (!props.stacked) return { from: '0', to: v.toFixed() }
      const from = run
      run = run.plus(v)
      return { from: from.toFixed(), to: run.toFixed() }
    })
  }),
)
const scale = computed(() =>
  linearScale(
    spans.value.flatMap((row) => row.map((s) => s.to)),
    plot.value.h,
  ),
)
const y = (amount: string): number => MARGIN.top + scale.value.y(amount)
const zeroY = computed(() => y('0'))

const band = computed(() => plot.value.w / Math.max(props.buckets.length, 1))
const bandX = (b: number): number => MARGIN.left + b * band.value
const barWidth = computed(() => {
  const inner = band.value * 0.7
  const n = props.stacked ? 1 : Math.max(props.series.length, 1)
  return Math.max(Math.min(inner / n - (props.stacked ? 0 : GAP), MAX_BAR), 1)
})
const barX = (b: number, s: number): number => {
  const n = props.stacked ? 1 : props.series.length
  const total = n * barWidth.value + (n - 1) * GAP
  const start = bandX(b) + (band.value - total) / 2
  return props.stacked ? start : start + s * (barWidth.value + GAP)
}

const bars = computed(() =>
  props.buckets.flatMap((_, b) =>
    props.series.map((s, i) => {
      const span = spans.value[b]?.[i] ?? { from: '0', to: '0' }
      const a = y(span.from)
      const z = y(span.to)
      return {
        b,
        i,
        colour: colour(s),
        pattern: props.patternId(s.colour - 1),
        x: barX(b, i),
        y: Math.min(a, z),
        h: Math.max(Math.abs(a - z), 0),
        click: props.activatable(b, i),
      }
    }),
  ),
)

const warnings = computed(() =>
  props.buckets.flatMap((bk, b) => {
    const tops = props.series.flatMap((_, i) =>
      props.incomplete(b, i) ? [{ i, top: props.stacked ? stackTop(b) : barTop(b, i) }] : [],
    )
    if (tops.length === 0) return []
    return props.stacked
      ? [{ key: bk.first, x: barX(b, 0) + barWidth.value / 2, y: stackTop(b) }]
      : tops.map((w) => ({
          key: `${bk.first}-${String(w.i)}`,
          x: barX(b, w.i) + barWidth.value / 2,
          y: w.top,
        }))
  }),
)
function barTop(b: number, i: number): number {
  return y(spans.value[b]?.[i]?.to ?? '0')
}
function stackTop(b: number): number {
  return Math.min(...(spans.value[b] ?? []).map((s) => y(s.to)), zeroY.value)
}

const step = computed(() => thinLabels(props.buckets.length, plot.value.w))
const axis = computed(() =>
  props.buckets.flatMap((b, i) =>
    i % step.value === 0
      ? [{ i, text: bucketLabel({ ...b, so_far: false }, props.kind, ctx.value, t) }]
      : [],
  ),
)

const legend = computed(() => {
  let x = MARGIN.left
  return props.series.map((s) => {
    const item = { name: s.name, colour: colour(s), pattern: props.patternId(s.colour - 1), x }
    x += s.name.length * 7 + 36
    return item
  })
})

const hovered = ref(-1)
const shown = computed(() =>
  hovered.value >= 0 ? hovered.value : props.focused && props.active >= 0 ? props.active : -1,
)
const tip = computed(() => {
  const b = shown.value
  if (b < 0 || b >= props.buckets.length) return null
  const lines = props.series.map((_, i) => ({
    text: props.itemText(b, i),
    marker: props.marked(b, i),
  }))
  const footer = props.footer(b)
  if (footer !== '') lines.push({ text: footer, marker: false })
  const title = props.title(b)
  const chars = Math.max(title.length, ...lines.map((l) => l.text.length + 3))
  const w = chars * 7 + 24
  const h = 20 + (lines.length + 1) * 18
  const centre = bandX(b) + band.value / 2
  const left =
    centre + band.value / 2 + w + 8 > props.width - 8
      ? centre - band.value / 2 - w - 8
      : centre + band.value / 2 + 8
  return { title, lines, x: Math.max(left, 4), y: MARGIN.top, w, h }
})
</script>

<template>
  <g class="o-column">
    <g class="o-column__grid">
      <g v-for="tick in scale.ticks" :key="tick">
        <line
          :x1="MARGIN.left"
          :x2="MARGIN.left + plot.w"
          :y1="y(tick)"
          :y2="y(tick)"
          :class="{ 'o-column__zero': y(tick) === zeroY }"
        />
        <text
          :x="MARGIN.left - 8"
          :y="y(tick)"
          class="o-column__tick"
          text-anchor="end"
          dy="0.32em"
        >
          {{ format(tick) }}
        </text>
      </g>
    </g>
    <text
      v-for="a in axis"
      :key="a.i"
      :x="bandX(a.i) + band / 2"
      :y="height - 8"
      class="o-column__tick"
      text-anchor="middle"
    >
      {{ a.text }}
    </text>

    <g class="o-column__legend">
      <g v-for="l in legend" :key="l.name">
        <rect :x="l.x" y="8" width="12" height="12" :fill="l.colour" />
        <rect
          class="o-chart__pattern"
          :x="l.x"
          y="8"
          width="12"
          height="12"
          :fill="`url(#${l.pattern})`"
        />
        <text :x="l.x + 18" y="14" class="o-column__name" dy="0.32em">{{ l.name }}</text>
      </g>
    </g>

    <g
      v-for="(bk, b) in buckets"
      :key="bk.first"
      @mouseenter="hovered = b"
      @mouseleave="hovered = -1"
    >
      <rect class="o-column__hit" :x="bandX(b)" :y="MARGIN.top" :width="band" :height="plot.h" />
      <rect
        v-if="focused && active === b"
        class="o-column__focus"
        :x="bandX(b) + 1"
        :y="MARGIN.top"
        :width="band - 2"
        :height="plot.h"
        fill="none"
        stroke-width="2"
      />
    </g>
    <g v-for="bar in bars" :key="`${String(bar.b)}-${String(bar.i)}`">
      <rect
        class="o-chart__mark o-column__bar"
        :class="{ 'o-column__bar--click': bar.click }"
        :x="bar.x"
        :y="bar.y"
        :width="barWidth"
        :height="bar.h"
        :fill="bar.colour"
        @mouseenter="hovered = bar.b"
        @mouseleave="hovered = -1"
        @click="bar.click && emit('activate', bar.b, bar.i)"
      />
      <rect
        class="o-chart__pattern o-column__bar"
        :x="bar.x"
        :y="bar.y"
        :width="barWidth"
        :height="bar.h"
        :fill="`url(#${bar.pattern})`"
        pointer-events="none"
      />
    </g>

    <OIcon
      v-for="w in warnings"
      :key="w.key"
      :icon="TriangleAlert"
      class="o-column__warn"
      :data-key="w.key"
      :x="w.x - ICON / 2"
      :y="w.y - ICON - 4"
    />

    <g v-if="tip !== null" class="o-column__tip" data-testid="column-tip">
      <rect class="o-column__tip-box" :x="tip.x" :y="tip.y" :width="tip.w" :height="tip.h" rx="4" />
      <text :x="tip.x + 12" :y="tip.y + 22" class="o-column__tip-title">{{ tip.title }}</text>
      <g v-for="(l, i) in tip.lines" :key="i">
        <OIcon
          v-if="l.marker"
          :icon="TriangleAlert"
          class="o-column__tip-icon"
          :x="tip.x + 12"
          :y="tip.y + 22 + (i + 1) * 18 - 12"
        />
        <text
          :x="tip.x + (l.marker ? 32 : 12)"
          :y="tip.y + 22 + (i + 1) * 18"
          class="o-column__tip-line"
        >
          {{ l.text }}
        </text>
      </g>
    </g>
  </g>
</template>

<style scoped>
.o-column__grid line {
  stroke: var(--o-color-border-subtle);
  stroke-width: 1px;
}
.o-column__grid .o-column__zero {
  stroke: var(--o-color-border);
}
.o-column__tick {
  fill: var(--o-color-text-muted);
  font-size: var(--o-text-sm);
  font-variant-numeric: var(--o-font-numeric);
}
.o-column__name {
  fill: var(--o-color-text);
  font-size: var(--o-text-sm);
}
.o-column__bar {
  stroke: var(--o-color-surface);
  stroke-width: 1px;
}
.o-column__bar--click {
  cursor: pointer;
}
.o-column__hit {
  fill: transparent;
}
.o-column__focus {
  stroke: var(--o-color-focus);
}
.o-column__warn,
.o-column__tip-icon {
  color: var(--o-color-warning);
  inline-size: var(--o-icon-sm);
  block-size: var(--o-icon-sm);
}
.o-column__tip-box {
  fill: var(--o-color-surface);
  stroke: var(--o-color-border);
  stroke-width: 1px;
}
.o-column__tip-title {
  fill: var(--o-color-text);
  font-size: var(--o-text-sm);
  font-weight: var(--o-weight-semibold);
}
.o-column__tip-line {
  fill: var(--o-color-text);
  font-size: var(--o-text-sm);
  font-variant-numeric: var(--o-font-numeric);
}
</style>

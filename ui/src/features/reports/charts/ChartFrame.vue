<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, useId, watch } from 'vue'
import { announce } from '@/shell/announce'
import { useChartHeight } from './height'

/**
 * The frame every report chart sits in (FEAT-REPORTS-BASIC 8.2, 8.3): an SVG that is one tab
 * stop. Arrow keys move between points or bars (up and down too for `ranked` bars) and announce
 * each one's text; Enter does what a click does. The slot draws the marks and the focus mark.
 */
export interface ChartItem {
  id: string
  /** What a screen reader hears and the tooltip shows. */
  text: string
  /** Whether Enter (like a click) opens something. */
  activatable: boolean
  /**
   * Stacked columns: the parts of this item that Up and Down step through, in stacking order.
   * `series` is the part's series index; Enter on a part emits `activate-segment`.
   */
  segments?: readonly { series: number; text: string; activatable: boolean }[]
}

const props = defineProps<{
  /** The accessible name, e.g. "Net worth, Jan 2026 to Dec 2026". */
  name: string
  /** One sentence for screen readers (the headline). */
  summary: string
  items: readonly ChartItem[]
  /** Horizontal bars: up and down move as well as left and right. */
  ranked?: boolean
  /** The colour key, an HTML list above the chart that wraps (FEAT-REPORTS-BASIC 7.3, 8.3). */
  legend?: readonly { name: string; colour: number }[]
}>()
const emit = defineEmits<{
  activate: [id: string]
  'activate-segment': [id: string, series: number]
}>()

/** Distinct hatchings, one per chart colour, for forced-colours mode. */
const PATTERNS = 8

const height = useChartHeight()
const uid = useId()
const summaryId = `${uid}-summary`
const patternId = (index: number): string => `${uid}-pattern-${String(index % PATTERNS)}`

const active = ref(-1)
/** The focused part of the active item (index into its `segments`), or -1 for the item itself. */
const segment = ref(-1)
watch(active, () => {
  segment.value = -1
})
/** Whether the chart really has DOM focus: the focus mark shows only then. */
const hasFocus = ref(false)
// New data may have fewer points than the old: keep the position inside it.
watch(
  () => props.items.length,
  (count) => {
    if (count === 0) active.value = -1
    else if (active.value >= count) active.value = count - 1
  },
)
const activeId = computed(() => props.items[active.value]?.id ?? null)

const width = ref(640)
const root = ref<HTMLElement | null>(null)
let observer: ResizeObserver | undefined
onMounted(() => {
  if (typeof ResizeObserver === 'undefined' || !root.value) return
  observer = new ResizeObserver(([entry]) => {
    if (entry && entry.contentRect.width > 0) width.value = entry.contentRect.width
  })
  observer.observe(root.value)
})
onBeforeUnmount(() => observer?.disconnect())

function move(to: number): void {
  if (props.items.length === 0) return
  active.value = Math.min(Math.max(to, 0), props.items.length - 1)
  const item = props.items[active.value]
  if (item) announce(item.text)
}

function onBlur(): void {
  hasFocus.value = false
}

function onFocus(): void {
  hasFocus.value = true
  if (active.value < 0 && props.items.length > 0) active.value = 0
}

function moveSegment(by: 1 | -1): boolean {
  const parts = props.items[active.value]?.segments
  if (!parts || parts.length === 0) return false
  const next = Math.min(Math.max(segment.value + by, -1), parts.length - 1)
  segment.value = next
  const part = parts[next]
  if (part) announce(part.text)
  return true
}

function onKey(e: KeyboardEvent): void {
  if ((e.key === 'ArrowUp' || e.key === 'ArrowDown') && !props.ranked) {
    if (!moveSegment(e.key === 'ArrowUp' ? 1 : -1)) return
    e.preventDefault()
    return
  }
  const forward = e.key === 'ArrowRight' || (props.ranked && e.key === 'ArrowDown')
  const back = e.key === 'ArrowLeft' || (props.ranked && e.key === 'ArrowUp')
  if (forward || back) move(active.value + (forward ? 1 : -1))
  else if (e.key === 'Home') move(0)
  else if (e.key === 'End') move(props.items.length - 1)
  else if (e.key === 'Enter') {
    const item = props.items[active.value]
    const part = segment.value >= 0 ? item?.segments?.[segment.value] : undefined
    if (item && part) {
      if (part.activatable) emit('activate-segment', item.id, part.series)
    } else if (item?.activatable) emit('activate', item.id)
  } else return
  e.preventDefault()
}
</script>

<template>
  <div
    ref="root"
    class="o-chart"
    role="group"
    tabindex="0"
    aria-roledescription="chart"
    :aria-label="name"
    :aria-describedby="summaryId"
    @focus="onFocus"
    @blur="onBlur"
    @keydown="onKey"
  >
    <span :id="summaryId" class="o-visually-hidden">{{ summary }}</span>
    <ul v-if="legend !== undefined && legend.length > 0" class="o-chart__legend">
      <li v-for="l in legend" :key="l.name" class="o-chart__legend-item">
        <span
          class="o-chart__swatch"
          :style="{
            '--o-swatch': `var(--o-color-chart-${String(l.colour)})`,
            '--o-hatch': `${String(((l.colour - 1) * 45) % 180)}deg`,
            '--o-hatch-gap': '3px',
            '--o-hatch-width': `${String(1 + ((l.colour - 1) % 3))}px`,
          }"
        />
        {{ l.name }}
      </li>
    </ul>
    <svg
      class="o-chart__svg"
      :width="width"
      :height="height"
      :viewBox="`0 0 ${String(width)} ${String(height)}`"
      aria-hidden="true"
      focusable="false"
    >
      <defs>
        <pattern
          v-for="i in PATTERNS"
          :id="patternId(i - 1)"
          :key="i"
          width="8"
          height="8"
          patternUnits="userSpaceOnUse"
          :patternTransform="`rotate(${String(((i - 1) * 45) % 180)})`"
        >
          <rect width="8" height="8" fill="Canvas" />
          <line x1="0" y1="0" x2="0" y2="8" stroke="CanvasText" :stroke-width="1 + ((i - 1) % 3)" />
        </pattern>
      </defs>
      <!-- Slot marks that carry a series colour add a sibling with
           class "o-chart__pattern" and fill url(#patternId): it shows in forced colours only. -->
      <slot
        :active="active"
        :active-id="activeId"
        :focused="hasFocus && active >= 0"
        :segment="items[active]?.segments?.[segment]?.series ?? -1"
        :width="width"
        :height="height"
        :pattern-id="patternId"
      />
    </svg>
  </div>
</template>

<style scoped>
.o-chart {
  width: 100%;
  border-radius: var(--o-radius-md);
}
.o-chart__legend {
  display: flex;
  flex-wrap: wrap;
  gap: var(--o-space-2) var(--o-space-4);
  margin: 0 0 var(--o-space-2);
  padding: 0;
  list-style: none;
  font-size: var(--o-text-sm);
  color: var(--o-color-text);
}
.o-chart__legend-item {
  display: inline-flex;
  align-items: center;
  gap: var(--o-space-2);
  min-inline-size: 0;
  overflow-wrap: anywhere;
}
.o-chart__swatch {
  flex: none;
  inline-size: var(--o-space-3);
  block-size: var(--o-space-3);
  background: var(--o-swatch);
}
.o-chart__svg {
  display: block;
  width: 100%;
  overflow: visible;
}
.o-chart__svg :deep(.o-chart__mark) {
  transition:
    opacity var(--o-duration-slow),
    transform var(--o-duration-slow);
}
.o-chart__svg :deep(.o-chart__pattern) {
  display: none;
}
/* The warning icon above an incomplete mark and in tooltips. */
.o-chart__svg :deep(.o-chart__warn),
.o-chart__svg :deep(.o-chart__tip-icon) {
  color: var(--o-color-warning);
  inline-size: var(--o-icon-sm);
  block-size: var(--o-icon-sm);
}
@media (prefers-reduced-motion: reduce) {
  .o-chart__svg :deep(.o-chart__mark) {
    transition: none;
  }
}
@media (forced-colors: active) {
  .o-chart__swatch {
    background: repeating-linear-gradient(
      var(--o-hatch),
      Canvas 0 var(--o-hatch-gap),
      CanvasText var(--o-hatch-gap) calc(var(--o-hatch-gap) + var(--o-hatch-width))
    );
    outline: 1px solid CanvasText;
  }
  .o-chart__svg :deep(.o-chart__pattern) {
    display: inline;
  }
}
</style>

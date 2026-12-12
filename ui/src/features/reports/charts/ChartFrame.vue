<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, useId, watch } from 'vue'
import { announce } from '@/shell/announce'
import { usePrefsStore } from '@/stores/prefs'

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
}

const props = defineProps<{
  /** The accessible name, e.g. "Net worth, Jan 2026 to Dec 2026". */
  name: string
  /** One sentence for screen readers (the headline). */
  summary: string
  items: readonly ChartItem[]
  /** Horizontal bars: up and down move as well as left and right. */
  ranked?: boolean
}>()
const emit = defineEmits<{ activate: [id: string] }>()

/** Chart height per density (FEAT-REPORTS-BASIC 8.4). */
const HEIGHTS = { comfortable: 320, compact: 260 } as const
/** Distinct hatchings, one per chart colour, for forced-colours mode. */
const PATTERNS = 8

const prefs = usePrefsStore()
const height = computed(() => HEIGHTS[prefs.prefs.density])
const uid = useId()
const summaryId = `${uid}-summary`
const patternId = (index: number): string => `${uid}-pattern-${String(index % PATTERNS)}`

const active = ref(-1)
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

function onKey(e: KeyboardEvent): void {
  const forward = e.key === 'ArrowRight' || (props.ranked && e.key === 'ArrowDown')
  const back = e.key === 'ArrowLeft' || (props.ranked && e.key === 'ArrowUp')
  if (forward || back) move(active.value + (forward ? 1 : -1))
  else if (e.key === 'Home') move(0)
  else if (e.key === 'End') move(props.items.length - 1)
  else if (e.key === 'Enter') {
    const item = props.items[active.value]
    if (item?.activatable) emit('activate', item.id)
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
  .o-chart__svg :deep(.o-chart__pattern) {
    display: inline;
  }
}
</style>

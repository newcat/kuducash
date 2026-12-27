<script setup lang="ts">
import { TriangleAlert } from '@lucide/vue'
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import type { AggregateValuationDto, ShareDto } from '@/api/generated/types'
import KIcon from '@/design-system/components/KIcon.vue'
import { useFormat } from '@/i18n/context'
import { shareText } from '../share'
import ChartTooltip from './ChartTooltip.vue'
import type { TipLine } from './lineTypes'
import { linearScale } from './scale'

/**
 * Ranked horizontal bars (FEAT-REPORTS-BASIC 6), drawn inside a ChartFrame's slot: the name on
 * the left, the bar from a zero baseline, and "€4,120.80 · 13 %" on the right. The bar draws the
 * known part of its value; an incomplete one gets the warning icon, a stale one is marked in
 * the tooltip only (3.5). Lengths are pixels, not amounts (decision 13).
 */
export interface RankedBar {
  label: string
  amount: AggregateValuationDto
  share: ShareDto | null
  /** Drawn in the muted tone (Other) instead of the chart colour. */
  muted: boolean
  activatable: boolean
}

const props = defineProps<{
  bars: readonly RankedBar[]
  /** The money text of an amount in the report's currency. */
  format: (amount: string, commodity: string) => string
  /** The tooltip line of bar `i` (its name, amount and any marker text). */
  tipLine: (index: number) => TipLine
  /** From the frame's slot. */
  width: number
  height: number
  active: number
  focused: boolean
  patternId: (index: number) => string
}>()
const emit = defineEmits<{ activate: [index: number] }>()

const { t } = useI18n()
const ctx = useFormat()

const LABEL_WIDTH = 200
const VALUE_WIDTH = 170
const GAP = 8
const ICON = 16
const MAX_ROW = 40
const hovered = ref(-1)

const row = computed(() => Math.min(props.height / Math.max(props.bars.length, 1), MAX_ROW))
const labelWidth = computed(() => Math.min(LABEL_WIDTH, props.width * 0.3))
const barX = computed(() => labelWidth.value + GAP + ICON)
const barSpace = computed(() => Math.max(props.width - barX.value - VALUE_WIDTH - GAP, 1))
const scale = computed(() =>
  linearScale(
    props.bars.map((b) => b.amount.known.amount),
    barSpace.value,
  ),
)

const rows = computed(() =>
  props.bars.map((b, i) => {
    const top = i * row.value
    const thickness = row.value * 0.62
    return {
      i,
      b,
      top,
      mid: top + row.value / 2,
      y: top + (row.value - thickness) / 2,
      thickness,
      length: Math.max(barSpace.value - scale.value.y(b.amount.known.amount), 0),
      incomplete: b.amount.status === 'missing',
      // A level without shares ("—" in the table) shows the amount alone.
      value: [
        props.format(b.amount.known.amount, b.amount.known.commodity),
        ...(b.share === null ? [] : [shareText(b.share, ctx.value, t)]),
      ].join(' · '),
    }
  }),
)

const shown = computed(() =>
  hovered.value >= 0 ? hovered.value : props.focused && props.active >= 0 ? props.active : -1,
)
const tip = computed(() => {
  const r = rows.value[shown.value]
  if (r === undefined) return null
  return {
    tip: { title: r.b.label, lines: [props.tipLine(r.i)] },
    x: barX.value + r.length + GAP,
    flipX: barX.value + r.length - GAP,
    y: Math.min(r.top, Math.max(props.height - 80, 0)),
  }
})
const fill = (b: RankedBar) => (b.muted ? 'var(--k-color-text-muted)' : 'var(--k-color-chart-1)')
</script>

<template>
  <g class="k-ranked">
    <g
      v-for="r in rows"
      :key="r.i"
      class="k-ranked__row"
      @mouseenter="hovered = r.i"
      @mouseleave="hovered = -1"
    >
      <rect class="k-ranked__hit" x="0" :y="r.top" :width="width" :height="row" />
      <svg x="0" :y="r.top" :width="labelWidth" :height="row">
        <text x="0" :y="row / 2" dy="0.32em" class="k-ranked__label">{{ r.b.label }}</text>
      </svg>
      <KIcon
        v-if="r.incomplete"
        :icon="TriangleAlert"
        class="k-chart__warn"
        :width="ICON"
        :height="ICON"
        :x="labelWidth + GAP / 2"
        :y="r.mid - ICON / 2"
      />
      <rect
        class="k-chart__mark k-ranked__bar"
        :class="{ 'k-ranked__bar--click': r.b.activatable }"
        :x="barX"
        :y="r.y"
        :width="r.length"
        :height="r.thickness"
        :fill="fill(r.b)"
        @click="r.b.activatable && emit('activate', r.i)"
      />
      <!-- Every bar has the one chart colour, so one hatching (index 0) tells it in forced colours. -->
      <rect
        v-if="!r.b.muted"
        class="k-chart__pattern k-ranked__bar"
        :x="barX"
        :y="r.y"
        :width="r.length"
        :height="r.thickness"
        :fill="`url(#${patternId(0)})`"
        pointer-events="none"
      />
      <text :x="width" :y="r.mid" dy="0.32em" text-anchor="end" class="k-ranked__value">
        {{ r.value }}
      </text>
      <rect
        v-if="focused && active === r.i"
        class="k-ranked__focus"
        x="1"
        :y="r.top + 1"
        :width="width - 2"
        :height="row - 2"
        fill="none"
        stroke-width="2"
      />
    </g>
    <ChartTooltip
      v-if="tip !== null"
      :tip="tip.tip"
      :x="tip.x"
      :flip-x="tip.flipX"
      :y="tip.y"
      :chart-width="width"
      testid="ranked-tip"
    />
  </g>
</template>

<style scoped>
.k-ranked__label,
.k-ranked__value {
  fill: var(--k-color-text);
  font-size: var(--k-text-sm);
}
.k-ranked__value {
  font-variant-numeric: var(--k-font-numeric);
}
.k-ranked__bar {
  stroke: var(--k-color-surface);
  stroke-width: 1px;
}
.k-ranked__bar--click {
  cursor: pointer;
}
.k-ranked__hit {
  fill: transparent;
}
.k-ranked__focus {
  stroke: var(--k-color-focus);
}
</style>

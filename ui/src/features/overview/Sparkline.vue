<script setup lang="ts">
import Decimal from 'decimal.js'
import { computed } from 'vue'
import type { DecimalText } from '@/api/generated/types'

/**
 * A line through `values`, drawn to fit its own range (FEAT-OVERVIEW 2.1). A `null` value is an
 * incomplete point: the line breaks there and it is never drawn as zero (FEAT-REPORTS-BASIC 3.5).
 * Geometry only: decimals stay decimals; `toNumber()` is called on the final coordinates (plan
 * decision 11). Decorative, the tile's text carries the figures.
 */
const props = defineProps<{ values: readonly (DecimalText | null)[] }>()

const WIDTH = 120
const HEIGHT = 32
const PAD = 2

interface Dot {
  x: number
  y: number
}

const segments = computed<Dot[][]>(() => {
  const known = props.values.filter((v): v is DecimalText => v !== null).map((v) => new Decimal(v))
  if (known.length === 0) return []
  const lo = Decimal.min(...known)
  const range = Decimal.max(...known).minus(lo)
  const last = Math.max(props.values.length - 1, 1)
  const out: Dot[][] = []
  let run: Dot[] = []
  props.values.forEach((v, i) => {
    if (v === null) {
      if (run.length > 0) out.push(run)
      run = []
      return
    }
    const x = PAD + ((WIDTH - 2 * PAD) * i) / last
    // A flat series sits in the middle.
    const up = range.isZero() ? new Decimal(0.5) : new Decimal(v).minus(lo).div(range)
    const y = new Decimal(HEIGHT - PAD).minus(up.mul(HEIGHT - 2 * PAD)).toNumber()
    run.push({ x, y })
  })
  if (run.length > 0) out.push(run)
  return out
})

const round = (n: number) => String(Math.round(n * 100) / 100)
const lines = computed(() =>
  segments.value
    .filter((s) => s.length > 1)
    .map((s) => s.map((d, i) => `${i === 0 ? 'M' : 'L'}${round(d.x)} ${round(d.y)}`).join(' ')),
)
const dots = computed(() => segments.value.filter((s) => s.length === 1).map((s) => s[0] as Dot))
</script>

<template>
  <svg
    class="sparkline"
    :viewBox="`0 0 ${String(WIDTH)} ${String(HEIGHT)}`"
    preserveAspectRatio="none"
    aria-hidden="true"
    focusable="false"
  >
    <path v-for="d in lines" :key="d" class="sparkline__line" :d="d" />
    <circle
      v-for="(dot, i) in dots"
      :key="i"
      class="sparkline__dot"
      :cx="dot.x"
      :cy="dot.y"
      r="2"
    />
  </svg>
</template>

<style scoped>
.sparkline {
  display: block;
  inline-size: 100%;
  block-size: var(--o-space-7);
  overflow: visible;
}
.sparkline__line {
  fill: none;
  stroke: var(--o-color-chart-1);
  stroke-width: 2;
  stroke-linecap: round;
  stroke-linejoin: round;
  vector-effect: non-scaling-stroke;
}
.sparkline__dot {
  fill: var(--o-color-chart-1);
}
</style>

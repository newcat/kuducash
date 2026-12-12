<script setup lang="ts">
/**
 * The recessive grid, value ticks and bucket labels every report chart shares (8.2). `y` maps a
 * decimal string to a pixel; `axis` gives each label's pixel `x`.
 */
defineProps<{
  ticks: readonly string[]
  left: number
  /** The plot's right edge. */
  right: number
  y: (amount: string) => number
  zeroY: number
  format: (amount: string) => string
  axis: readonly { i: number; x: number; text: string }[]
  /** The baseline of the bucket labels. */
  axisY: number
}>()
</script>

<template>
  <g class="o-grid">
    <g v-for="tick in ticks" :key="tick">
      <line
        :x1="left"
        :x2="right"
        :y1="y(tick)"
        :y2="y(tick)"
        :class="{ 'o-grid__zero': y(tick) === zeroY }"
      />
      <text :x="left - 8" :y="y(tick)" class="o-grid__tick" text-anchor="end" dy="0.32em">
        {{ format(tick) }}
      </text>
    </g>
    <text
      v-for="a in axis"
      :key="a.i"
      :x="a.x"
      :y="axisY"
      class="o-grid__tick"
      text-anchor="middle"
    >
      {{ a.text }}
    </text>
  </g>
</template>

<style scoped>
.o-grid line {
  stroke: var(--o-color-border-subtle);
  stroke-width: 1px;
}
.o-grid .o-grid__zero {
  stroke: var(--o-color-border);
}
.o-grid__tick {
  fill: var(--o-color-text-muted);
  font-size: var(--o-text-sm);
  font-variant-numeric: var(--o-font-numeric);
}
</style>

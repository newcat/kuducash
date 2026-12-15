<script setup lang="ts">
import type { TextSegmentDto } from '@/api/generated/types'

/**
 * A result's description or note with the match marked (FEAT-SEARCH 4.5). The core cuts the text;
 * a `<mark>` is announced by screen readers, and carries weight, not colour.
 */
defineProps<{ segments: readonly TextSegmentDto[] }>()
</script>

<template>
  <span class="result-text"
    ><template v-for="(s, i) in segments" :key="i"
      ><mark v-if="s.marked" class="result-text__mark">{{ s.text }}</mark
      ><template v-else>{{ s.text }}</template></template
    ></span
  >
</template>

<style scoped>
.result-text__mark {
  background: transparent;
  color: inherit;
  font-weight: var(--k-weight-semibold);
}
</style>

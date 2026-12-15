<script setup lang="ts">
import { computed } from 'vue'
import KTooltip from '@/design-system/components/KTooltip.vue'
import { notePreview } from './note'

/**
 * A note's first line below a description (FEAT-REGISTER 3.1; the payment text in the
 * import review, FEAT-IMPORT-BANK 5.1). Text of several lines shows its first line ending
 * in "…", the full text in a tooltip and for screen readers. Nothing for blank text.
 */
const props = defineProps<{ text: string | null }>()
const preview = computed(() => notePreview(props.text))
</script>

<template>
  <span v-if="preview && !preview.more" class="k-note-line">{{ preview.first }}</span>
  <span v-else-if="preview" class="k-note-line">
    <KTooltip :text="text ?? ''">
      <span aria-hidden="true">{{ preview.first }}…</span>
    </KTooltip>
    <span class="k-visually-hidden">{{ text }}</span>
  </span>
</template>

<style scoped>
.k-note-line {
  font-size: var(--k-text-sm);
  color: var(--k-color-text-muted);
}
</style>

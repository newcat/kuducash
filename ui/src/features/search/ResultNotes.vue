<script setup lang="ts">
import { computed } from 'vue'
import type { TextSegmentDto } from '@/api/generated/types'
import KTooltip from '@/design-system/components/KTooltip.vue'
import { notesPreview } from './present'
import ResultText from './ResultText.vue'

/**
 * A result's notes beneath its description (FEAT-SEARCH 4.2), as the register's note line
 * (FEAT-REGISTER 3.1) with the matches marked: notes of several lines show their first line
 * ending in "…", the full text in a tooltip and for screen readers. Nothing for blank notes.
 */
const props = defineProps<{ segments: readonly TextSegmentDto[] | null }>()
const preview = computed(() => notesPreview(props.segments))
</script>

<template>
  <span v-if="preview && !preview.more"><ResultText :segments="preview.first" /></span>
  <span v-else-if="preview">
    <KTooltip :text="preview.text">
      <span aria-hidden="true"><ResultText :segments="preview.first" />…</span>
    </KTooltip>
    <span class="k-visually-hidden">{{ preview.text }}</span>
  </span>
</template>

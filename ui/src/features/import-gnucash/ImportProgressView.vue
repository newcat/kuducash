<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { ImportPhaseDto } from '@/api/generated/types'
import OButton from '@/design-system/components/OButton.vue'

/**
 * The progress of a check or an import (FEAT-IMPORT-GNUCASH 2.6): the phase in a live
 * region (AC31), a progress bar and Cancel.
 */
const props = defineProps<{
  progress: { phase: ImportPhaseDto; done: number; total: number } | null
  /** The phase before the first answer. */
  start: ImportPhaseDto
  cancellable: boolean
  /** The text of a phase; the GnuCash import's by default. */
  phaseLabel?: (phase: ImportPhaseDto) => string
}>()
const emit = defineEmits<{ cancel: [] }>()
const { t } = useI18n()

const phase = computed(() => props.progress?.phase ?? props.start)
/** 0–100, or null while the phase's size isn't known yet. */
const percent = computed(() => {
  const p = props.progress
  if (p === null || p.total <= 0) return null
  return Math.min(100, Math.floor((p.done * 100) / p.total))
})
</script>

<template>
  <div class="progress">
    <p class="progress__phase" aria-live="polite">
      {{ phaseLabel ? phaseLabel(phase) : t(`import.phase.${phase}`) }}
    </p>
    <div
      class="progress__track"
      role="progressbar"
      :aria-label="t('import.progress.label')"
      aria-valuemin="0"
      aria-valuemax="100"
      :aria-valuenow="percent ?? undefined"
    >
      <div
        class="progress__bar"
        :class="{ 'progress__bar--unknown': percent === null }"
        :style="percent === null ? undefined : { inlineSize: `${String(percent)}%` }"
      />
    </div>
    <div>
      <OButton :disabled="!cancellable" @click="emit('cancel')">{{
        t('import.progress.cancel')
      }}</OButton>
    </div>
  </div>
</template>

<style scoped>
.progress {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-4);
}
.progress__phase {
  margin: 0;
}
.progress__track {
  block-size: var(--o-space-2);
  border-radius: var(--o-radius-md);
  background: var(--o-color-border-subtle);
  overflow: hidden;
}
.progress__bar {
  block-size: 100%;
  background: var(--o-color-accent);
}
.progress__bar--unknown {
  inline-size: calc(100% / 3);
}
</style>

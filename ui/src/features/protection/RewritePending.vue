<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { RewritePhaseDto } from '@/api/generated/types'
import KPending from '@/design-system/components/KPending.vue'

/** A rewrite in progress (FEAT-BOOK-ENCRYPTION 7.2): its phase, and Cancel until replacing. */
const props = defineProps<{ phase: RewritePhaseDto | null }>()
const emit = defineEmits<{ cancel: [] }>()
const { t } = useI18n()
const ORDER: RewritePhaseDto[] = ['checking_space', 'writing', 'verifying', 'replacing', 'done']
const progress = computed(() =>
  props.phase === null ? 0 : (ORDER.indexOf(props.phase) / (ORDER.length - 1)) * 100,
)
const cancellable = computed(() => props.phase !== 'replacing' && props.phase !== 'done')
</script>

<template>
  <div class="rewrite">
    <p class="rewrite__phase" aria-live="polite">
      {{ t(`protection.phase.${phase ?? 'checking_space'}`) }}
    </p>
    <KPending :progress="progress" :cancellable="cancellable" @cancel="emit('cancel')" />
  </div>
</template>

<style scoped>
.rewrite {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-3);
}
.rewrite__phase {
  margin: 0;
}
</style>

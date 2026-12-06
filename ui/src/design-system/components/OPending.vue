<script setup lang="ts">
import { LoaderCircle } from '@lucide/vue'
import { ProgressIndicator, ProgressRoot } from 'reka-ui'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import OButton from './OButton.vue'
import OIcon from './OIcon.vue'

const { progress = null, cancellable } = defineProps<{
  progress?: number | null
  cancellable?: boolean
}>()
defineEmits<{ cancel: [] }>()
const { t } = useI18n()
const translate = computed(() => `translateX(-${String(100 - (progress ?? 0))}%)`)
</script>

<template>
  <div class="o-pending" role="status">
    <ProgressRoot
      v-if="progress !== null"
      class="o-pending__bar"
      :model-value="progress"
      :aria-label="t('ds.pending.label')"
    >
      <ProgressIndicator class="o-pending__fill" :style="{ transform: translate }" />
    </ProgressRoot>
    <template v-else>
      <OIcon :icon="LoaderCircle" class="o-pending__spinner" />
      <span>{{ t('ds.pending.label') }}</span>
    </template>
    <OButton v-if="cancellable" variant="ghost" @click="$emit('cancel')">
      {{ t('ds.pending.cancel') }}
    </OButton>
  </div>
</template>

<style scoped>
.o-pending {
  display: flex;
  align-items: center;
  gap: var(--o-space-3);
  color: var(--o-color-text-muted);
}
.o-pending__bar {
  position: relative;
  overflow: hidden;
  flex: 1;
  block-size: var(--o-space-2);
  border-radius: var(--o-radius-full);
  background: var(--o-color-surface-sunken);
}
.o-pending__fill {
  inline-size: 100%;
  block-size: 100%;
  background: var(--o-color-accent);
  transition: transform var(--o-duration-base) var(--o-ease-standard);
}
.o-pending__spinner {
  animation: o-spin calc(var(--o-duration-slow) * 4) linear infinite;
}
@keyframes o-spin {
  to {
    transform: rotate(1turn);
  }
}
/* A static indicator under reduced motion (§7). */
@media (prefers-reduced-motion: reduce) {
  .o-pending__spinner {
    animation: none;
  }
  .o-pending__fill {
    transition: none;
  }
}
</style>

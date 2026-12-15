<script setup lang="ts">
import { LoaderCircle } from '@lucide/vue'
import { ProgressIndicator, ProgressRoot } from 'reka-ui'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import KButton from './KButton.vue'
import KIcon from './KIcon.vue'

const { progress = null, cancellable } = defineProps<{
  progress?: number | null
  cancellable?: boolean
}>()
defineEmits<{ cancel: [] }>()
const { t } = useI18n()
const translate = computed(() => `translateX(-${String(100 - (progress ?? 0))}%)`)
</script>

<template>
  <div class="k-pending" role="status">
    <ProgressRoot
      v-if="progress !== null"
      class="k-pending__bar"
      :model-value="progress"
      :aria-label="t('ds.pending.label')"
    >
      <ProgressIndicator class="k-pending__fill" :style="{ transform: translate }" />
    </ProgressRoot>
    <template v-else>
      <KIcon :icon="LoaderCircle" class="k-pending__spinner" />
      <span>{{ t('ds.pending.label') }}</span>
    </template>
    <KButton v-if="cancellable" variant="ghost" @click="$emit('cancel')">
      {{ t('ds.pending.cancel') }}
    </KButton>
  </div>
</template>

<style scoped>
.k-pending {
  display: flex;
  align-items: center;
  gap: var(--k-space-3);
  color: var(--k-color-text-muted);
}
.k-pending__bar {
  position: relative;
  overflow: hidden;
  flex: 1;
  block-size: var(--k-space-2);
  border-radius: var(--k-radius-full);
  background: var(--k-color-surface-sunken);
}
.k-pending__fill {
  inline-size: 100%;
  block-size: 100%;
  background: var(--k-color-accent);
  transition: transform var(--k-duration-base) var(--k-ease-standard);
}
.k-pending__spinner {
  animation: k-spin calc(var(--k-duration-slow) * 4) linear infinite;
}
@keyframes k-spin {
  to {
    transform: rotate(1turn);
  }
}
/* A static indicator under reduced motion (§7). */
@media (prefers-reduced-motion: reduce) {
  .k-pending__spinner {
    animation: none;
  }
  .k-pending__fill {
    transition: none;
  }
}
</style>

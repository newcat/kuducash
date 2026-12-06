<script setup lang="ts">
import { CircleAlert } from '@lucide/vue'
import OIcon from './OIcon.vue'

defineProps<{
  /** Inside OField, which owns the live region. */
  silent?: boolean
}>()
</script>

<template>
  <!-- Announced politely, never as an alert while typing (§11). -->
  <div class="o-field-error" :aria-live="silent ? undefined : 'polite'">
    <OIcon :icon="CircleAlert" />
    <span><slot /></span>
  </div>
</template>

<style scoped>
.o-field-error {
  display: flex;
  align-items: flex-start;
  gap: var(--o-space-2);
  color: var(--o-color-danger);
  font-size: var(--o-text-sm);
  line-height: var(--o-text-sm-lh);
}
</style>
